//! THROWAWAY spike: prove tray title + click-to-toggle egui window + no Dock icon.
//! Run: cargo run --example tray_spike
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use eframe::egui;
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

struct Spike {
    tray: TrayIcon,
    titles: mpsc::Receiver<String>,
    toggle: Arc<AtomicBool>,
    visible: bool,
    tab: usize,
    last_title: String,
}

impl eframe::App for Spike {
    // Runs even while the window is hidden (eframe 0.38), woken by request_repaint().
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        while let Ok(title) = self.titles.try_recv() {
            self.tray.set_title(Some(&title));
            self.last_title = title;
        }
        if self.toggle.swap(false, Ordering::SeqCst) {
            self.visible = !self.visible;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(self.visible));
            if self.visible {
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            }
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if ui.ctx().input(|i| i.viewport().close_requested()) {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Visible(false));
            self.visible = false;
        }
        egui::CentralPanel::default().show(ui, |ui| {
            ui.horizontal(|ui| {
                for (i, name) in ["Today", "Week", "Month"].iter().enumerate() {
                    ui.selectable_value(&mut self.tab, i, *name);
                }
            });
            ui.separator();
            ui.label(format!("menubar title is currently: {}", self.last_title));
        });
    }
}

fn icon() -> Icon {
    // 18x18 solid blue square; enough to see the item.
    let rgba: Vec<u8> = (0..18 * 18).flat_map(|_| [40u8, 120, 255, 255]).collect();
    Icon::from_rgba(rgba, 18, 18).expect("valid icon")
}

fn main() -> eframe::Result {
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([640.0, 420.0])
            .with_visible(false),
        ..Default::default()
    };
    options.event_loop_builder = Some(Box::new(|builder| {
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        builder.with_activation_policy(ActivationPolicy::Accessory);
    }));

    eframe::run_native(
        "copilot-meter spike",
        options,
        Box::new(|cc| {
            // Created inside the running event loop, on the main thread.
            let quit = MenuItem::new("Quit", true, None);
            let menu = Menu::new();
            menu.append(&quit).unwrap();
            let quit_id = quit.id().clone();

            let tray = TrayIconBuilder::new()
                .with_icon(icon())
                .with_title("1288/7000")
                .with_menu(Box::new(menu))
                .with_menu_on_left_click(false)
                .build()
                .expect("tray icon");

            let toggle = Arc::new(AtomicBool::new(false));
            let (tx, rx) = mpsc::channel();

            let (t, ctx) = (toggle.clone(), cc.egui_ctx.clone());
            TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = e
                {
                    t.store(true, Ordering::SeqCst);
                    ctx.request_repaint();
                }
            }));
            MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
                if e.id == quit_id {
                    std::process::exit(0);
                }
            })));

            // Background "poller": changes the title every 3 s.
            let ctx = cc.egui_ctx.clone();
            std::thread::spawn(move || {
                for n in 1.. {
                    std::thread::sleep(Duration::from_secs(3));
                    let _ = tx.send(format!("{}/7000", 1288 - n * 10));
                    ctx.request_repaint();
                }
            });

            Ok(Box::new(Spike {
                tray,
                titles: rx,
                toggle,
                visible: false,
                tab: 0,
                last_title: "1288/7000".into(),
            }))
        }),
    )
}
