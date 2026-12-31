use crate::{
    elevation::{self, Outcome},
    inventory::{self, Device},
    updates::{self, Offer},
};
use eframe::egui::Context;
use std::{
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
    time::Instant,
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tab {
    Devices,
    Updates,
    Issues,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Dialog {
    About,
    Device(usize),
    Offer(usize),
}

#[derive(Clone, Copy, PartialEq)]
pub enum Job {
    Inventory,
    Checking,
    Installing,
}

enum Event {
    Inventory(Result<Vec<Device>, String>),
    Checked(Result<Vec<Offer>, String>),
    Cached(String, Vec<Offer>),
    Finished(Outcome),
}

pub struct Model {
    pub devices: Vec<Device>,
    pub inventory_error: Option<String>,
    pub offers: Vec<Offer>,
    pub checked: Option<Instant>,
    pub query: String,
    pub tab: Tab,
    pub dialog: Option<Dialog>,
    pub notice: Option<(String, bool)>,
    pub job: Option<Job>,
    pub started: Instant,
    pub restart: bool,
    pub scroll_reset: bool,
    rx: Option<Receiver<Event>>,
}

impl Default for Model {
    fn default() -> Self {
        Self {
            devices: vec![],
            offers: vec![],
            checked: None,
            inventory_error: None,
            query: String::new(),
            tab: Tab::Devices,
            dialog: None,
            notice: None,
            job: None,
            started: Instant::now(),
            restart: false,
            scroll_reset: false,
            rx: None,
        }
    }
}

impl Model {
    pub fn switch(&mut self, tab: Tab) {
        self.tab = tab;
        self.query.clear();
        self.scroll_reset = true;
    }

    pub fn scan(&mut self, ctx: &Context, online: bool) {
        if self.job.is_some() {
            return;
        }
        self.dialog = None;
        self.notice = None;
        self.checked = None;
        self.offers.clear();
        self.started = Instant::now();
        self.job = Some(if online {
            Job::Checking
        } else {
            Job::Inventory
        });
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let ctx = ctx.clone();
        thread::spawn(move || {
            let _ = tx.send(Event::Inventory(inventory::scan()));
            ctx.request_repaint();
            if online {
                let result = match updates::scan(true) {
                    Ok(offers) => Event::Checked(Ok(offers)),
                    Err(message) => match updates::scan(false) {
                        Ok(offers) if !offers.is_empty() => Event::Cached(message, offers),
                        _ => Event::Checked(Err(message)),
                    },
                };
                let _ = tx.send(result);
                ctx.request_repaint();
            }
        });
    }

    pub fn request_install(&mut self, ctx: &Context, index: usize) {
        if self.job.is_some() || self.checked.is_none() || self.restart {
            return;
        }
        let Some(offer) = self.offers.get(index) else {
            return;
        };
        let (id, revision) = (offer.id.clone(), offer.revision);
        self.dialog = None;
        self.notice = None;
        self.job = Some(Job::Installing);
        self.started = Instant::now();
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let ctx = ctx.clone();
        thread::spawn(move || {
            let _ = tx.send(Event::Finished(elevation::request(&id, revision)));
            ctx.request_repaint();
        });
    }

    pub fn poll(&mut self, ctx: &Context) {
        while let Some(rx) = &self.rx {
            let result = match rx.try_recv() {
                Ok(event) => event,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.job = None;
                    self.rx = None;
                    self.notice = Some(("The task ended unexpectedly. Check again.".into(), true));
                    break;
                }
            };
            let mut refresh = false;
            match result {
                Event::Inventory(data) => {
                    if matches!(self.dialog, Some(Dialog::Device(_))) {
                        self.dialog = None;
                    }
                    self.inventory_error = data.as_ref().err().cloned();
                    self.devices = data.unwrap_or_default();
                    if self.job == Some(Job::Checking) {
                        continue;
                    }
                }
                Event::Cached(message, offers) => {
                    self.checked = None;
                    self.offers = offers;
                    self.notice = Some((message, true));
                    self.switch(Tab::Updates);
                }
                Event::Checked(data) => match data {
                    Err(message) => self.notice = Some((message, true)),
                    Ok(offers) => {
                        self.checked = Some(Instant::now());
                        self.offers = offers;
                        self.switch(if self.offers.is_empty() {
                            Tab::Devices
                        } else {
                            Tab::Updates
                        });
                    }
                },
                Event::Finished(result) => match result {
                    Outcome::Canceled => {
                        self.notice = Some(("Installation canceled.".into(), false))
                    }
                    Outcome::Failed(msg) => self.notice = Some((msg, true)),
                    Outcome::Installed => refresh = true,
                    Outcome::Restart => {
                        self.restart = true;
                        self.dialog = None;
                        self.offers.clear();
                        self.checked = None;
                        self.switch(Tab::Devices);
                    }
                },
            }
            self.rx = None;
            self.job = None;
            if refresh {
                self.scan(ctx, true);
                self.notice = Some(("Driver installed.".into(), false));
            }
        }
    }

    pub fn rows(&self) -> Vec<usize> {
        let query = self.query.trim().to_lowercase();
        let contains = |fields: &[&str]| {
            query.is_empty()
                || query
                    .split_whitespace()
                    .all(|q| fields.iter().any(|s| s.to_lowercase().contains(q)))
        };
        match self.tab {
            Tab::Updates => self
                .offers
                .iter()
                .enumerate()
                .filter(|(_, o)| contains(&[&o.title, &o.model, &o.class, &o.provider, &o.date]))
                .map(|(i, _)| i)
                .collect(),
            Tab::Devices | Tab::Issues => self
                .devices
                .iter()
                .enumerate()
                .filter(|(_, d)| {
                    (self.tab == Tab::Devices || d.problem.is_some())
                        && contains(&[
                            &d.name,
                            &d.class,
                            category(&d.class),
                            &d.provider,
                            &d.version,
                            &d.date,
                        ])
                })
                .map(|(i, _)| i)
                .collect(),
        }
    }
}

pub fn matches(device: &Device, offer: &Offer) -> bool {
    !offer.hardware_id.is_empty()
        && device
            .hardware_ids
            .iter()
            .any(|id| id.eq_ignore_ascii_case(&offer.hardware_id))
}

pub fn category(class: &str) -> &str {
    match class.to_ascii_lowercase().as_str() {
        "net" => "Network adapter",
        "display" => "Display adapter",
        "media" => "Audio & video",
        "audioendpoint" => "Audio endpoint",
        "hidclass" => "Human interface device",
        "usb" => "USB controller",
        "usbdevice" => "USB device",
        "scsiadapter" => "Storage controller",
        "diskdrive" => "Disk drive",
        "softwarecomponent" => "Software component",
        "softwaredevice" => "Software device",
        "system" => "System device",
        "printqueue" => "Print queue",
        "computer" => "Computer",
        "" => "Other",
        _ => class,
    }
}

pub fn download_size(bytes: u64) -> String {
    match bytes {
        0 => "Unknown".into(),
        1..1_000_000 => format!("{} KB", bytes.div_ceil(1000)),
        1_000_000..1_000_000_000 => format!("{:.1} MB", bytes as f64 / 1e6),
        _ => format!("{:.2} GB", bytes as f64 / 1e9),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn device() -> Device {
        Device {
            name: "Sample Audio".into(),
            class: "Media".into(),
            provider: "Example".into(),
            date: "2024-01-01".into(),
            version: "3.2".into(),
            hardware_ids: vec!["EXAMPLE\\DEVICE".into()],
            problem: None,
        }
    }
    fn offer() -> Offer {
        Offer {
            id: "".into(),
            revision: 1,
            title: "Audio package".into(),
            model: "Audio".into(),
            provider: "Example".into(),
            class: "Media".into(),
            hardware_id: "example\\device".into(),
            date: String::new(),
            size: 0,
            optional: true,
        }
    }
    #[test]
    fn links_only_nonempty_exact_ids() {
        let mut o = offer();
        assert!(matches(&device(), &o));
        o.hardware_id = "example".into();
        assert!(!matches(&device(), &o));
        o.hardware_id.clear();
        assert!(!matches(&device(), &o));
    }
    #[test]
    fn searches_across_fields_but_never_by_hardware_id() {
        let mut model = Model {
            devices: vec![device()],
            query: "AUDIO 3.2".into(),
            ..Default::default()
        };
        assert_eq!(model.rows(), [0]);
        model.query = "example\\device".into();
        assert!(model.rows().is_empty());
        model.switch(Tab::Issues);
        assert!(model.rows().is_empty());
        model.devices[0].problem = Some(28);
        assert_eq!(model.rows(), [0]);
    }
    #[test]
    fn a_failed_scan_is_not_an_empty_success() {
        let (tx, rx) = mpsc::channel();
        let mut m = Model {
            job: Some(Job::Checking),
            rx: Some(rx),
            ..Default::default()
        };
        tx.send(Event::Checked(Err("offline".into()))).unwrap();
        m.poll(&Context::default());
        assert_eq!(m.notice, Some(("offline".into(), true)));
        assert!(m.checked.is_none());
        assert!(m.job.is_none());
    }
    #[test]
    fn cached_offers_can_be_reviewed_but_never_installed() {
        let (tx, rx) = mpsc::channel();
        let mut m = Model {
            job: Some(Job::Checking),
            rx: Some(rx),
            ..Default::default()
        };
        tx.send(Event::Cached("offline".into(), vec![offer()]))
            .unwrap();
        let ctx = Context::default();
        m.poll(&ctx);
        assert_eq!(m.tab, Tab::Updates);
        assert_eq!(m.rows(), [0]);
        assert!(m.checked.is_none());
        m.request_install(&ctx, 0);
        assert!(m.job.is_none());
    }
    #[test]
    fn restart_clears_stale_offers_and_blocks_installation() {
        let (tx, rx) = mpsc::channel();
        let mut m = Model {
            job: Some(Job::Installing),
            rx: Some(rx),
            checked: Some(Instant::now()),
            dialog: Some(Dialog::Offer(0)),
            offers: vec![offer()],
            ..Default::default()
        };
        tx.send(Event::Finished(Outcome::Restart)).unwrap();
        m.poll(&Context::default());
        assert!(m.restart && m.offers.is_empty() && m.checked.is_none());
        assert!(m.dialog.is_none());
        m.request_install(&Context::default(), 0);
        assert!(m.job.is_none());
    }
}
