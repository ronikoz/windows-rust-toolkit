use eframe::egui;
#[derive(Default)]
struct App {
    query: String,
    reverse: bool,
    selected: usize,
}
impl eframe::App for App {
    fn ui(&mut self, root: &mut egui::Ui, _: &mut eframe::Frame) {
        root.ctx()
            .request_repaint_after(std::time::Duration::from_secs(1));
        egui::CentralPanel::default().show(root, |ui| {
            ui.horizontal(|ui| {
                let label = ui.label("Search");
                ui.text_edit_singleline(&mut self.query)
                    .labelled_by(label.id);
                if ui.button("Cancel").clicked() {
                    self.query.clear()
                }
            });
            ui.horizontal(|ui| {
                for i in 0..12 {
                    if ui
                        .add_sized([77., 24.], egui::Button::new(format!("Field {i}")))
                        .clicked()
                    {
                        self.reverse = !self.reverse
                    }
                }
            });
            ui.label(format!("Details {}", self.selected));
            let indices: Vec<_> = (0..50000)
                .filter(|i| self.query.is_empty() || i.to_string().contains(&self.query))
                .collect();
            egui::ScrollArea::vertical().show_rows(ui, 22., indices.len(), |ui, range| {
                for i in range {
                    let id = indices[if self.reverse {
                        indices.len() - 1 - i
                    } else {
                        i
                    }];
                    ui.horizontal(|ui| {
                        for _ in 0..12 {
                            if ui
                                .add_sized(
                                    [77., 22.],
                                    egui::Button::selectable(self.selected == id, id.to_string()),
                                )
                                .clicked()
                            {
                                self.selected = id
                            }
                        }
                    });
                }
            });
        });
    }
}
fn main() -> eframe::Result {
    eframe::run_native(
        "egui probe",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default().with_inner_size([1100., 700.]),
            ..Default::default()
        },
        Box::new(|_| Ok(Box::<App>::default())),
    )
}
