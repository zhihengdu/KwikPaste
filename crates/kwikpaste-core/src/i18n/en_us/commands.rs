use crate::i18n::keys::CommandKey as Key;

/// 返回美式英文 操作失败的根因文案。
pub fn label(key: Key) -> &'static str {
    match key {
        Key::ExportNoGroups => "Select at least one group or Ungrouped",
        Key::ExportPreviewChanged => "Export data changed. Preview again before confirming",
        Key::ExportEmpty => "There are no records to export in this scope",
        Key::ExportInvalidTarget => {
            "Choose a valid export folder or a file path with the matching extension"
        }
        Key::ExportExcelLimit => {
            "Content exceeds Excel cell or row limits. Use Markdown or a smaller scope"
        }
        Key::BackupPartialOverwrite => {
            "This backup contains only some records. Import it with Merge instead"
        }

        Key::DragSourceFilesMissing => "The dragged source files no longer exist",
        Key::DragImageMissing => "The image file no longer exists",
        Key::DragTextEmpty => "Text content is empty",
        Key::ExternalUrlUnsupported => "Only links starting with http or https can be opened",
        Key::FragmentUnavailable => "The selected text is no longer in this record",
        Key::SelectionMixedKinds => "Text can't be merged with images or files",
        Key::SelectionFilesMissing => "None of the selected images or files exist anymore",
        Key::QrCodeNotFound => "No QR code was found in this image",
        Key::SplitTextOnly => "Only text records can be split into words",
        Key::SplitSensitiveRedacted => "Sensitive content is redacted and can't be split",
        Key::PortableStorageFixed => {
            "KwikPaste Portable always keeps its data in the data folder next to the app"
        }
        Key::StorageInsufficientSpace => "There is not enough free space on the target disk to move your data",
        Key::StorageSpaceUnavailable => "Cannot read the target disk’s free space. Check folder permissions and connectivity",
        Key::StorageTargetHasData => "The target directory already contains KwikPaste data",
        Key::StorageInsideInstallDir => "The data directory can't be inside the KwikPaste install folder; it may be deleted on uninstall or reinstall",
        Key::StorageCustomUnavailable => "The custom data directory is unavailable. Reconnect it and restart KwikPaste before changing directories",
        Key::OfflineMode => "Offline mode is on. Turn it off in Preferences → General → More options",
    }
}
