//! 简体中文离线操作指南。

use super::Chapter;

/// 与意大利语指南保持相同章节结构的简体中文内容。
pub(super) const CHAPTERS_ZH: &[Chapter] = &[
    Chapter {
        title: "1. SaniKey-ng 的用途",
        body: r#"SaniKey-ng 为每个人配置的文档和信息准备本地查询。生成器读取源文件和维护的元数据，生成可查询的归档和静态网页。查询设计为离线运行；打开 USB 的计算机不需要安装 SaniKey-ng。

生成和分发是不同的工作。生成把结果写入个人配置的 local_build。完成启用人员的生成后，可以在「Export USB Linux」面板组装并验证多人镜像。随后选择 Linux 卷的根目录，检查文件系统和可用空间，明确确认目标，再开始复制和校验。最终摘要会区分已复制、复用、删除的文件以及写入的字节。

SaniKey-ng 不替代临床判断，也不会把复制品变成权威原件。源文档和维护的元数据仍是基础；提取结果、预览和报告都是派生物。DICOM 预览不具有诊断用途，DICOM 原件仍会保留。集成 USB 流程仅在 Linux 上可用；实体介质及其他操作系统需要单独完成资格确认。"#,
    },
    Chapter {
        title: "2. 人员与数据隔离",
        body: r#"配置文件可以包含一个或多个人员。每个人都有稳定 ID、显示名称，以及分别用于源文档、元数据和本地生成的路径。处理开始前会验证启用人员；preflight 出错时不会进入下一阶段。

完成 preflight 后可以查看摘要并复核重复文档。所选排除项只对当前会话生效，不会修改原始文件。文档、提取缓存、数据库、报告和生成页面必须留在相应人员的边界内；不要用共享源目录保存属于其他人员的内容。

为使 USB 导出清晰有序，请把原始文档放在源目录，只把维护的 TOML 放在 `metadata/`，并将数据库、缓存和页面保留在 `local_build/`；组装后会创建含 `documents/`、`medical_archive.db` 和 `web/` 的 `patients/<id-persona>/`。每个人使用稳定 ID，保留原始文件名，不要混合不同人员的文件。示例中的 `generated/` 只是说明，实际配置路径是 `local_build`。

纯合成示例：

    profiles/demo/accounts.toml
    patients/demo-person/
      documents/       # 此人员的合成源文件
      metadata/        # 此人员的维护信息和配置
      generated/       # 本地生成输出

这些名称只是可能的项目组织方式，并非程序强制路径。实际路径来自配置文件，可以是绝对路径，也可以按配置格式相对于规定的基础目录解析。"#,
    },
    Chapter {
        title: "3. 配置与元数据",
        body: r#"TOML 配置文件描述全局设置和人员。每个人至少需要 id、display_name、source_documents、metadata_directory、local_build、enabled，以及可选的 usb_uuid。配置还可以包含查询设置、摄取过滤器和元数据文件引用。

教学示例（值均为虚构）：

    [global]
    config_version = 1

    [[person]]
    id = "demo-person"
    display_name = "示例人员"
    source_documents = "../patients/demo-person/documents"
    metadata_directory = "../patients/demo-person/metadata"
    local_build = "../patients/demo-person/generated"
    usb_uuid = "SYNTHETIC-REPLACE-IF-REQUIRED"
    enabled = true

不要把示例直接当作可用配置；usb_uuid 是明确的虚构值，路径取决于文件位置。使用前必须在应用中验证配置。维护的元数据优先于提取值。桌面编辑器可以保存不完整的私有草稿，但只有有效应用才会更新活动文件；状态文件和导入输出可能被后续导入覆盖。

在「配置」中创建尚未配置的词典时，使用以 dizionario- 开头、以 .toml 结尾的名称，点击「创建空词典」。文件只会在人员 metadata 文件夹中不存在时创建。把显示的路径填入 Account 文件并应用、重新加载配置，再选择该词典编辑。要添加观察点，在「新观察点文件」中输入 .toml 名称，添加后编辑并应用草稿。

在「观察」中，「导入/更新观察」会导入数据并检查与维护观察点的冲突。可以为相关人员选择「排除该点」，然后在生成前重新运行 preflight。此选择只在当前会话有效：该点会从生成的观察序列排除，但测量仍可能出现在派生点、原始文档和提取报告中。维护文件和导入文件不会被修改。

从表格导入的点，其 ID 由规范化序列名称、解释后的日期、源索引、提取索引和行索引组成；源和提取索引从 1 开始，行索引为内部索引加 2。请在赋予临床含义前核对源单元格的值、格式和配置。

在 `observation_imports.toml` 中，可选列 `local_time` 使用 `HH:MM` 或 `HH:MM:SS`，`time_of_day` 接受 `morning`、`midday`、`evening` 或意大利语对应词。日期单元格中的明确时间会保留；同一行出现两个不同时间会报错。图表把时段放在约定位置，不把它们当作测量时间，也不会从自由备注推导时间。XLS/XLSX 时间转换修复只影响新导入；要替换旧输出必须重新导入。重新导入会清除旧排除选择，并可能覆盖生成输出。"#,
    },
    Chapter {
        title: "4. 安装指南",
        body: r#"## 先决条件

所需工具取决于要处理的格式。Office 转换根据格式需要 Pandoc 或 LibreOffice；扫描 PDF 的 OCR 需要 PDFium 和带有预期语言模型的 Tesseract。缺少部分转换器时应用仍可启动，但会保留已登记的原始文档并提示无法生成派生表示。

## 源文件与准备

扫描以只读方式访问源目录，应用配置的包含和排除过滤器，并记录识别出的文档。重复项会为诊断保留，随后在处理视图中去重。支持的归档可以暂存；提取文件是派生物，不会替代原始容器。

完成 preflight 后，在「AIFA」页点击「复核 AIFA 引用」加载所选人员的药物。可以按名称、活性成分或自由文本搜索，选择精确候选或待复核候选并确认；SaniKey-ng 在保存引用前验证 FI 和 RCP。验证失败时不会保存引用，错误会显示在药物旁和总消息中；也可以明确指定非 AIFA 状态。

支持格式取决于文档类型和已安装工具。当前目录涵盖文本、PDF、Markdown、HTML、JPEG/PNG 图像、部分 Office 格式和 DICOM。Office 转换按格式需要 Pandoc 或 LibreOffice；扫描 PDF 的 OCR 需要 PDFium 和预期语言模型的 Tesseract。转换器缺失或失败可能产生警告，同时保留已登记的原始文档而不生成派生表示。

源图像不会直接执行 OCR。DICOM 原件始终保留；预览只用于查询，不是诊断图像。投入使用前应查看生成警告，并确认预期文档都存在。"#,
    },
    Chapter {
        title: "5. 生成输出",
        body: r#"每个人的生成结果写入 `local_build`。主要结构示例：

    generated/                     # 例如 local_build
      cache/extracted_text.json    # 提取产生的缓存
      database/medical_archive.db  # 查询用 SQLite 数据库
      web/
        index.html                 # 静态入口
        app.js
        style.css
        assets/
      rendered-documents/          # 某些格式的生成表示
      web/data/                    # 给前端的 JSON
      manifests/manifest.json      # 生成摘要
      reports/build_report.json    # 数量、重复项和警告
      checksums.sha256             # 本地工件摘要

实际结构还可能包含参数输出、DICOM 材料、渲染文档和药品说明书。缓存是派生物并限定在人员范围内；full、validation 和强制 OCR 模式不会复用缓存。`manifest.json` 记录 schema 版本、人员 ID、模式、文档数、警告和生成时间；`build_report.json` 记录数量、重复项和警告消息；`checksums.sha256` 包含本地工件摘要。这些文件用于检查和验证，本身不是 USB 复制收据。

`manifests/manifest.json` 的合成示例：

    {
      "schema_version": 1,
      "patient_id": "demo-person",
      "build_mode": "incremental",
      "documents": 2,
      "warnings": 1,
      "generated_at": "2026-01-15T10:30:00Z"
    }

这些 ID 和数值仅供说明，不代表任何人员或真实生成。进度条按选定人员和已完成阶段的指示权重组合；百分比不是剩余时间估计。单个文档 OCR 期间进度可能不变。100% 表示选定人员处理完成，但仍需检查结果和警告。静态前端使用相对引用，应能从 `file://` 离线打开；这不单独证明所有浏览器或介质都已完成资格确认。"#,
    },
    Chapter {
        title: "6. 从生成到 USB",
        body: r#"分发前确认配置和元数据有效、生成已完成、报告没有意外警告，并确认本地前端可以离线打开。权威原件应单独保存；本地目录可能包含健康数据，必须加以保护。

Linux USB 面板把启用人员的生成结果组装到新的镜像目录，拒绝已存在或与输入重叠的目标，并验证 manifest、checksums、链接、数据库和前端。镜像根目录包含 `index.html`、`assets/sanikey-logo.svg`、`SANIKEY-MANIFEST.json`，以及 `patients/<id-persona>/` 下的 `medical_archive.db`、文档、前端、说明书、渲染文档、技术材料和 DICOM 文件（存在时）。每个人还会得到包含复制信息、版本和策略的 `web/usb-info.js`。

Linux 复制更新所选卷中的 `SaniKey` 文件夹：其中的文件可能被替换或删除，卷中的其他文件保持不变。卷必须已挂载，目标根目录必须已经存在。复制前读取挂载点、文件系统、UUID 和可用空间，并应用配置的 UUID、exFAT 要求和最小空间余量。同步拒绝重叠树和符号链接，验证写入文件；过时文件只会在 SaniKey-ng 管理的内容中移除，卷上的其他文件保持不变。界面要求明确确认并显示验证结果。 请打开卷中的 `SaniKey/index.html`；卷根目录中的旧副本不会被删除。

镜像包含文档和健康信息。manifest 包含人员 ID、显示名称、配置 UUID 和 checksums；`usb-info.js` 包含人员 UUID 和生成详情。把介质和临时镜像视为私有数据，授权复制前核对目标，不要在公开日志或报告中分享这些文件。此 GUI 的应用和 USB 生成是 Linux 专用；实体 USB、Windows 和 macOS 仍需单独资格确认，临时目录测试不能证明真实介质可用。静态查询不需要打开索引的计算机运行本地服务。"#,
    },
    Chapter {
        title: "7. 警告、错误与恢复",
        body: r#"生成可能以非阻塞警告结束，例如外部转换器不可用或无法产生有效派生物。应阅读 `reports/build_report.json` 和应用摘要；警告数量本身不能证明预期内容完整。

如果 `build_all` 期间某个人失败，已经完成的人员输出会保留，以便增量恢复。不要在不了解生成文件和权威文件的情况下手动删除输出来“从头开始”。缓存可按生成模式失效或排除，源文件仍保持隔离。

退出桌面应用时，请等待正在运行的操作完成，再选择「保存会话并关闭」；工作线程运行期间不能保存。请先保存或放弃「配置」中的草稿；未保存的草稿文本不会包含在会话中。应用会保存可验证的选择、已完成的生成结果和 USB 镜像，供以后恢复。下次启动时，应用会检查配置文件和输入指纹，并在恢复前请求确认。输入有变化时，受影响的生成结果和 USB 镜像会失效；观察冲突会重新发现，USB 复制也必须重新验证。选择「不保存并退出」则不会保存会话。由于 SaniKey-ng 未验证私有目录 ACL，Windows 上禁用会话保存和恢复。

发生错误时，记录选定人员、阶段、代码和诊断消息，但不要把临床内容复制到共享工单或日志。诊断 logging 和 trace 可能包含私有数据，需要明确启用；程序启动时默认关闭。公开报告只使用合成 fixture。"#,
    },
    Chapter {
        title: "8. 术语与限制",
        body: r#"生成：对单个人员进行本地处理，产生数据库、导出、前端和报告。

维护元数据：由操作员提供或修正、优先于派生值的信息。

派生物：由提取、转换、预览或生成产生的文件，可以重建，不能替代原件。

Manifest：生成的结构化摘要，不是分发证书。

离线前端：不需要 SaniKey-ng 服务的静态页面和本地资源；预期输出可以从 file:// 打开。

USB：最终产品必须复制到预期卷并完成验证。本版本尚未完成实体介质的端到端组装和使用资格确认。

本指南说明已经实现的功能和已知资格限制；不保证所有转换器均可用，也不代表 Windows、macOS 或真实 USB 介质已经完成资格确认。"#,
    },
    Chapter {
        title: "9. 帮助、偏好与日志",
        body: r#"从侧边导航打开「帮助」。「打开完整指南」会在独立窗口中显示本手册，并提供可导航目录。「配置」打开独立于配置文件的个人偏好：语言、字体、界面和编辑器大小、文字颜色及背景。颜色和字体会预览；点击「保存 GUI 设置」保存并应用语言。控件会提示低对比度。

「初始编辑器」偏好提供引导式、TOML 高级和外部编辑器模式。选择外部编辑器后可以指定要启动的程序。在配置页点击「打开外部编辑器」时，SaniKey-ng 创建私有临时文件并传给程序。保存后点击「从编辑器导入修改」显式加载到 SaniKey-ng 草稿；这一步不会把草稿应用到配置文件。检查并验证导入文本后再点击「应用」。「关闭编辑器会话」只删除临时文件，不会终止外部程序。

从帮助面板打开「日志」窗口。选择「事件」「诊断」或「完整 Trace」，再应用级别。诊断和 Trace 可能记录健康数据、路径及 GUI 中显示的其他私有文字；本会话必须先勾选明确同意。事件不会记录 GUI 私有文字。日志在启动时关闭，仅限当前会话，不能重建过去操作；Trace 和诊断覆盖范围逐步完善，可能遗漏信息。把日志文件视为私有数据，分享前检查内容。"#,
    },
    Chapter {
        title: "10. 配置文件与错误",
        body: concat!(
            r#"## 文件和格式

### `accounts.toml`
包含全局设置和人员信息，定义其他文件所依赖的路径与引用。

### 搜索词典
`search.dictionary` 指定的 TOML 文件保存规范词、同义词和月份。路径可以是全局或人员级；参数规则引用词典中的术语。

### 共享参数规则
共享文件在词典旁时名为 `parameters.toml`；没有词典时预期路径为 `metadata/parameters.common.toml`。使用共享规则的人员以此为基础。

### 人员参数规则 — `parameters.toml`
人员 metadata 目录中的文件可新增或替换同 ID 的共享规则。术语必须存在于配置的词典中。

### `problems.toml`
保存人员维护的问题记录。相关元数据会引用其 ID。

### `medications.toml`
保存维护的药物，以及治疗和说明书使用的 ID。

### `medication_leaflets.toml`
把药物关联到本地 FI/RCP 文件，并记录明确不可用的 AIFA 条目；`medication_id` 必须引用 `medications.toml`。

### `therapies.toml`
描述治疗及其药物引用；ID 和日期应与 `medications.toml` 一起核对。

### `procedures.toml`
保存 ID 唯一、日期可选的维护操作记录。

### `observations.toml`
保存人员维护的观察记录。不要与导入观察混为一谈。

### `observations/series.toml`
定义观察点所用的系列和单位。`observations/` 下的点文件必须引用现有系列 ID。

### `observation_imports.toml`
把源文件和列映射到系列及导入点。它依赖 `accounts.toml`、文档目录和系列；导入输出单独保存。

### `timeline_events.toml`
保存维护的事件及文档引用；ID 应保持稳定。

### `document_tags.toml`
把标签关联到发现的文档 ID；源文件或筛选条件变化后应重新检查引用。

### `clinical_summary.toml`
保存维护的临床摘要，与生成的摘要和其他输出分开。

### 观察点与导入状态
`observations/` 下的点文件会动态发现。`observations/import_state.toml`、`observations/imported/import_state.toml`、`observations/imported/series.toml` 和 `observations/imported/points.toml` 是导入器状态或输出；不要通过修改它们来纠正源数据。

## 依赖关系与建议顺序

    accounts.toml
        ↓ 定义路径和引用
    维护的文件和人员参数
        ↓ 使用已配置的 ID 和目录
    observation_imports.toml
        ↓ 读取源文件并生成派生输出
    preflight → 导入 → 构建 → 验证 USB 导出

`accounts.toml` 是主配置文件，包含 `[global]` 和 `[[person]]`。schema 版本是 `global.config_version`，`global.repository_version` 是兼容别名。每个人定义 `id`、`display_name`、`source_documents`、`metadata_directory`、`local_build`、`enabled`，并可选 `usb_uuid`。相对路径从配置文件目录解析；配置文件位于 `config/` 时也可相对仓库根目录解析。源、metadata 和输出路径必须保持分离。

全局 `[global.ui]`、`[global.search]`、`[global.ingestion]`、`[global.usb]` 提供默认值。人员的 `ui` 和 `search` 可覆盖全局值，`ingestion.exclude_patterns` 和 `include_patterns` 会加入全局列表。UI 支持 `accent_color` `#rrggbb`、`compact`/`comfortable`、`default_tab`（`advanced`/`documents`/`timeline`/`summary`）、`timeline_order`（`asc`/`desc`）、`document_link_mode` `usb-relative`、`subtitle`、`background_image` 和 0 到 1 的 `background_opacity`。默认包含 `#2563eb`、`comfortable`、`documents`、`desc`、`usb-relative`、`0.1`。Search 可使用 `search.dictionary` 和正数 `advanced_index_warning_mb`。USB 使用 `usb_uuid`、`require_exfat`、正数 `min_free_space_mb` 和 `copy_strategy`（`portable` 或 `rsync-preferred`）。未知键会被拒绝。

`search.dictionary` 指向的 TOML 词典包含 `terms` 和 `months` 映射；每个规范键对应一组扩展词。过滤器是路径模式，不是正则表达式。

人员 metadata 目录中的维护 TOML 包括 `clinical_summary.toml`、`document_tags.toml`、`medication_leaflets.toml`、`medications.toml`、`observations.toml`、`procedures.toml`、`problems.toml`、`therapies.toml` 和 `timeline_events.toml`。`medication_leaflets.toml` 可以包含 `leaflet` 和 `unavailable`。`[[problem]]` 需要 `id`、`title`；`[[medication]]` 需要 `id`、`name`，可选 `active_ingredient`、`form`、`strength_per_unit`；`[[leaflet]]` 需要 `medication_id`、`codice_sis`、`aic6`，可选 `downloaded_at`、`source_fingerprint`；`[[unavailable]]` 需要 `medication_id`，`reason` 只能是 `non_aifa`。`[[therapy]]` 需要 `medication_id`；`[[procedure]]` 需要 `id`、`title`；`[[observation]]` 需要 `id`、`kind`、`value`；`[[event]]` 需要 `id`、`title`。维护文件是权威输入，导入数据和输出文件是派生物；不要发明键，使用引导编辑器或程序创建的空模板。

`observations/series.toml` 的每个 `[[series]]` 需要 `id`、`name`、`value_type`；可选 `unit`、`description`、`synonyms`，`warn_duplicate_same_day` 默认 true。观察点需要 `id`、`series_id`、`observation_date`、`source_type`、`source_reference`，还可以有 `local_time`、`time_of_day`、`numeric_value`、`text_value`、`systolic`、`diastolic`、`pulse`、`note`。

`observation_imports.toml` 需要 `series` 和 `source`；每个 `[[source]]` 需要 `path`，并至少有一个带 `series_id` 和 `[source.columns]` 的提取。选项包括 `sheet`、`header_row`、`header_rows`、`data_start_row`、`fill_down`、`layout`、`matrix`、`note_columns`、`note_join`、`static_note`、`date_policy`、`skip_invalid_dates`，以及含 `column` 和 regex `pattern` 的 `compound_value`。columns 角色包括 `date`、`numeric_value`、`text_value`、`systolic`、`diastolic`、`pulse`、`local_time`、`time_of_day`；相对路径按 `source_documents` 解析。`parameters.toml` 的 `number_formats` 支持 `integer`、`decimal-comma`、`decimal-point`、`grouped-comma-decimal-point`、`grouped-point-decimal-comma`；`conversions` 含 `from_unit`、`to_unit`、`multiplier`、`offset`。

当 `layout = "repeating_matrix"` 时，`matrix.year`、`matrix.start_month` 和 `matrix.date_column_start` 必须是数字；最后一项表示日期起始列，列号从 1 开始。`matrix.value_rows` 是非空的数值行标签列表。`matrix.block_height` 表示块高度，默认值为标签数量加 1。`matrix.date_column`、`matrix.label_column` 和 `matrix.value_column` 是提取使用的虚拟列名，默认分别为 `Data`、`label` 和 `value`。表头中的日期变小时，月份递增。使用 `date_policy = "year_start"` 或 `"period_start"` 时，分配的日期是约定的近似日期，不能证明测量发生的具体日期；`exact` 则要求可识别的日期。

参数规则文件可以是公共文件和人员文件。`[discovery]` 支持正数 `min_label_length`、`max_label_length`、`max_label_words`、`min_occurrences`、`min_distinct_documents`、`min_distinct_dates` 及 `excluded_labels`。`[parameters.<id>]` 需要 `display_name`、`term`、`version`、`value_type`（`scalar`/`qualified-scalar`）、`number_formats`、`unit_policy`（`required`、`allowed-but-unknown`、`assume-configured-unit`）和 `enabled`。可选字段包括 `series_id`、`units`、`canonical_unit`、`assumed_unit`、`minimum`、`maximum`、`document_categories`、`required_context`、`excluded_context`、`conversions`、`specimen`、`default_specimen_labels`。验证器会拒绝未知键、缺少必填字段、不支持的枚举和倒置区间。

桌面偏好是用户私有数据，独立于配置文件，生成器不需要它们。TOML 草稿可以不完整地保存，但只有验证后才能应用。若活动文件被外部修改，应重新加载并比较，不要直接覆盖。

## 消息与错误

面板把结果分类为配置、隐私或 USB。「已取消」表示协作式取消；目标可能已部分更新，重试前先检查卷。生成警告不一定阻止结果，应查看人员报告和缺少的派生物。

对于 `accounts.toml` 或 metadata TOML，语法、未知键、必填字段、枚举或类型无效表示解析器不能建立配置；修正指定行后重新验证。重复 ID 或缺失引用需要唯一 ID 和更新引用。缺失、不可读、重叠的路径或已存在的目标需要修正路径和权限，不要移动源文件。导入时核对列名、日期/时间格式和与维护点的冲突，不要为意外解释的日期赋予临床含义。

生成中的读取、转换或数据库错误表示文件不可访问、转换器缺失/失败或工件无效；查看技术报告、检查原件并修正后重试。USB 的源或 manifest 无效时重新验证/组装；空间不足时释放超过配置余量的空间；UUID、文件系统、挂载或身份改变时停止并重新选择卷。复制或校验失败后查看摘要，并在同一卷上重试。复制到 `SaniKey` 文件夹会保留卷中的其他文件。

内部本地化代码表示错误族，而不是固定文本列表：`config.*`、`profile.*`、`accounts.*`、`dictionary.*`、`metadata.*`、`clinical_summary.*`、`document_tags.*`、`problems.*`、`medications.*`、`medication_leaflets.*`、`therapies.*`、`procedures.*`、`timeline_events.*`、`observations.*`、`observation_imports.*`、`import_state.*`、`series.*`、`points.*`、`parameter_rules.*`、`parameters.*`、`parameter_slices.*`、`build.*`、`container_staging.*`、`containers.*`、`inventory.*`、`document.*`、`documents.*`、`frontend.*`、`database.*`、`usb.*`、`usb_copy.*`、`usb_image.*`、`linux_volume.*`、`aifa.*`、`dicom.*`、`dicom_media.*`、`dicom_previews.*`、`viewer.*`、`export.*`、`exports.*`、`report.*`、`manifest.*`、`privacy.*`、`desktop.*`、`config_editor.*`、`editor.*`、`settings.*`、`session.*`、`cli.*`、`operation.*`。

意大利语补充 `guide_error_reference_it.md` 汇总了已盘点的稳定 ID 错误及已核对的处理建议，也记录了已检查的无 ID 消息和动态详情类别。测试会比较源码与指南中已知的字面 ID，但不能证明形式上的完整性，也不验证每一项处理建议。路径、操作系统原因以及服务、UDisks/polkit、转换器和库的详情仍会变化，未被穷尽列举。请结合操作上下文阅读完整消息，记录阶段、ID 和尝试过的补救措施；不要分享个人路径、诊断日志或健康数据。"#,
            "\n\n",
            include_str!("guide_error_reference_it.md")
        ),
    },
];

#[cfg(test)]
mod tests {
    use super::CHAPTERS_ZH;

    #[test]
    fn zhong_wen_zhinan_han_gai_shi_ge_zhang_jie_he_jishu_yinyong() {
        assert_eq!(CHAPTERS_ZH.len(), 10);
        for chapter in CHAPTERS_ZH {
            assert!(!chapter.title.trim().is_empty());
            assert!(!chapter.body.trim().is_empty());
            assert!(!chapter.title.contains("A cosa serve"));
            assert!(!chapter.body.contains("Questa guida descrive"));
        }
        for token in [
            "accounts.toml",
            "observation_imports.toml",
            "medical_archive.db",
            "SANIKEY-MANIFEST.json",
            "source_fingerprint",
            "local_time",
            "time_of_day",
            "non_aifa",
        ] {
            assert!(
                CHAPTERS_ZH
                    .iter()
                    .any(|chapter| chapter.body.contains(token)),
                "简体中文指南缺少技术引用 {token}"
            );
        }
        let usb = CHAPTERS_ZH[5].body;
        assert!(usb.contains("`SaniKey` 文件夹"));
        assert!(usb.contains("其他文件保持不变"));
    }
}
