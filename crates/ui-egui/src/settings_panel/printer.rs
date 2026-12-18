//! Printer settings section: the kit's `printer_settings_section`, its changes as engine commands.

use crate::*;
use lumaprint_ui_kit::{PrinterSettingsAction, PrinterSettingsView, printer_settings_section};

impl LumaPrintApp {
    pub(crate) fn draw_printer_settings_section(&mut self, ui: &mut Ui) {
        let t = self.tokens;
        let view = PrinterSettingsView {
            settings: &self.session.doc.printer,
            printers: &self.session.system_printers,
            custom_media: &self.session.doc.user_backup.custom_media,
            fixed_paper: None,
        };
        let Some(action) = printer_settings_section(ui, &t, &view) else {
            return;
        };
        self.exec(match action {
            PrinterSettingsAction::SelectQueue(queue) => EngineCommand::SelectPrinterQueue(queue),
            PrinterSettingsAction::RefreshPrinters => EngineCommand::RefreshPrinters,
            PrinterSettingsAction::SetMediaKey(key) => EngineCommand::SetMediaKey(key),
            PrinterSettingsAction::SetPaperSizeKey(key) => EngineCommand::SetPaperSizeKey(key),
            PrinterSettingsAction::SetInputSlotKey(slot) => EngineCommand::SetInputSlotKey(slot),
            PrinterSettingsAction::SetPaperSource { source, borderless } => {
                EngineCommand::SetPaperSource { source, borderless }
            }
            PrinterSettingsAction::SetResolutionKey(res) => EngineCommand::SetResolutionKey(res),
            PrinterSettingsAction::SetPrintQuality(q) => EngineCommand::SetPrintQuality(q),
            PrinterSettingsAction::SetDetailed(d) => EngineCommand::SetDetailedPrinterSettings(d),
        });
    }
}
