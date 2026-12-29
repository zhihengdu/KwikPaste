use crate::i18n::keys::CommandKey as Key;

/// 返回简体中文 操作失败的根因文案。
pub fn label(key: Key) -> &'static str {
    match key {
        Key::ExportNoGroups => "请选择至少一个分组或未分组",
        Key::ExportPreviewChanged => "导出内容已变化，请重新预览后确认",
        Key::ExportEmpty => "所选范围没有可导出的记录",
        Key::ExportInvalidTarget => "请选择有效的导出目录或对应格式的文件路径",
        Key::ExportExcelLimit => {
            "内容超过 Excel 的单元格或行数限制，请改用 Markdown 或缩小导出范围"
        }
        Key::BackupPartialOverwrite => "这个备份只包含部分记录，请用合并导入",

        Key::DragSourceFilesMissing => "拖拽源文件已不存在",
        Key::DragImageMissing => "图片文件已不存在",
        Key::DragTextEmpty => "文本内容为空",
        Key::ExternalUrlUnsupported => "只能打开 http 或 https 开头的链接",
        Key::FragmentUnavailable => "所选内容已不在这条记录中",
        Key::SelectionMixedKinds => "文本不能和图片、文件一起合并",
        Key::SelectionFilesMissing => "选中的图片和文件都已不存在",
        Key::QrCodeNotFound => "图片里没有识别到二维码",
        Key::SplitTextOnly => "只有文本记录可以拆词",
        Key::SplitSensitiveRedacted => "敏感内容已脱敏显示，不能拆词",
        Key::PortableStorageFixed => "便携版的数据固定保存在程序文件夹的 data 目录里",
        Key::StorageInsufficientSpace => "目标磁盘的可用空间不足，无法迁移数据",
        Key::StorageSpaceUnavailable => "无法读取目标磁盘的可用空间，请检查目录权限或连接状态",
        Key::StorageTargetHasData => "目标目录里已有快贴数据",
        Key::StorageInsideInstallDir => {
            "数据目录不能放在快贴的安装目录里，卸载或重装时可能被一并删除"
        }
        Key::StorageCustomUnavailable => "自定义数据目录当前不可用，请重新连接后重启快贴再更改目录",
        Key::OfflineMode => "已开启离线模式，可在「偏好设置 → 通用 → 更多选项」里关闭",
    }
}
