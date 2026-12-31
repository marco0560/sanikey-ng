//! Traduzioni dei descrittori strutturati della copia USB.
//!
//! Le varianti con lo stesso ID conservano il dettaglio del template italiano.

pub(super) fn copy_templates(id: &str, italian: &str) -> Option<[&'static str; 5]> {
    match (id, italian) {
        (
            "usb.copy.managed_directory_invalid",
            "cartella USB non sicura o non verificabile: {reason}",
        ) => Some([
            "USB folder is unsafe or cannot be verified: {reason}",
            "Der USB-Ordner ist unsicher oder nicht überprüfbar: {reason}",
            "la carpeta USB no es segura o no se puede verificar: {reason}",
            "USB 文件夹不安全或无法验证：{reason}",
            "مجلد USB غير آمن أو يتعذر التحقق منه: {reason}",
        ]),
        ("usb.copy.root_manifest_unverified", "manifest USB sorgente assente") => Some([
            "source USB manifest is missing",
            "Das USB-Quellmanifest fehlt",
            "falta el manifiesto USB de origen",
            "缺少源 USB 清单",
            "ملف بيان USB المصدر مفقود",
        ]),
        ("usb.copy.root_manifest_unverified", "manifest USB sorgente modificato") => Some([
            "source USB manifest changed",
            "Das USB-Quellmanifest wurde geändert",
            "el manifiesto USB de origen ha cambiado",
            "源 USB 清单已更改",
            "تغير ملف بيان USB المصدر",
        ]),
        (
            "usb.copy.linux_volume_identity_changed",
            "mount o identità del volume Linux cambiati durante la copia USB",
        ) => Some([
            "Linux volume mount or identity changed during USB copying",
            "Mount oder Identität des Linux-Datenträgers hat sich während des USB-Kopiervorgangs geändert",
            "el montaje o la identidad del volumen Linux cambió durante la copia USB",
            "USB 复制过程中 Linux 卷的挂载点或标识发生变化",
            "تغيرت نقطة تركيب وحدة تخزين Linux أو هويتها أثناء نسخ USB",
        ]),
        ("usb.copy.source_destination_overlap", "sorgente e volume USB si sovrappongono") => {
            Some([
                "source and USB volume overlap",
                "Quelle und USB-Datenträger überschneiden sich",
                "el origen y el volumen USB se solapan",
                "源和 USB 卷重叠",
                "يتداخل المصدر ووحدة تخزين USB",
            ])
        }
        ("usb.copy.root_manifest_unverified", "manifest USB root in collisione o non sicuro") => {
            Some([
                "USB root manifest conflicts with another entry or is unsafe",
                "Das USB-Stammmanifest kollidiert mit einem anderen Eintrag oder ist unsicher",
                "el manifiesto de la raíz USB entra en conflicto con otro elemento o no es seguro",
                "USB 根目录清单与其他条目冲突或不安全",
                "يتعارض ملف بيان جذر USB مع عنصر آخر أو أنه غير آمن",
            ])
        }
        (
            "usb.copy.root_manifest_unverified",
            "manifest USB root non verificabile; nessun file sarà rimosso",
        ) => Some([
            "USB root manifest cannot be verified; no files will be removed",
            "Das USB-Stammmanifest kann nicht überprüft werden; es werden keine Dateien entfernt",
            "no se puede verificar el manifiesto de la raíz USB; no se eliminará ningún archivo",
            "无法验证 USB 根目录清单；不会删除任何文件",
            "تعذر التحقق من ملف بيان جذر USB؛ لن تُحذف أي ملفات",
        ]),
        (
            "usb.copy.root_manifest_unverified",
            "manifest USB root contiene una persona non valida",
        ) => Some([
            "USB root manifest contains an invalid person",
            "Das USB-Stammmanifest enthält eine ungültige Person",
            "el manifiesto de la raíz USB contiene una persona no válida",
            "USB 根目录清单包含无效的人员条目",
            "يحتوي ملف بيان جذر USB على شخص غير صالح",
        ]),
        ("usb.copy.root_manifest_unverified", "manifest USB root contiene un path non sicuro") => {
            Some([
                "USB root manifest contains an unsafe path",
                "Das USB-Stammmanifest enthält einen unsicheren Pfad",
                "el manifiesto de la raíz USB contiene una ruta no segura",
                "USB 根目录清单包含不安全的路径",
                "يحتوي ملف بيان جذر USB على مسار غير آمن",
            ])
        }
        (
            "usb.copy.root_manifest_unverified",
            "manifest USB root contiene un percorso non attribuibile a SaniKey",
        ) => Some([
            "USB root manifest contains a path not attributable to SaniKey",
            "Das USB-Stammmanifest enthält einen Pfad, der SaniKey nicht zugeordnet werden kann",
            "el manifiesto de la raíz USB contiene una ruta que no se puede atribuir a SaniKey",
            "USB 根目录清单包含无法归属于 SaniKey 的路径",
            "يحتوي ملف بيان جذر USB على مسار لا يمكن نسبته إلى SaniKey",
        ]),
        (
            "usb.copy.root_manifest_unverified",
            "un artefatto USB root dichiarato nel manifest è alterato e non esiste nella nuova immagine",
        ) => Some([
            "a USB root artifact listed in the manifest has been modified and is absent from the new image",
            "Ein im USB-Stammmanifest aufgeführtes Artefakt wurde verändert und fehlt im neuen Abbild",
            "un artefacto de la raíz USB declarado en el manifiesto fue modificado y no existe en la nueva imagen",
            "清单中列出的 USB 根目录文件已被修改，且不在新映像中",
            "عُدّل ملف في جذر USB مدرج في البيان وهو غير موجود في الصورة الجديدة",
        ]),
        (
            "usb.copy.root_manifest_unverified",
            "journal USB root non corrispondente alla nuova immagine",
        ) => Some([
            "USB root journal does not match the new image",
            "Das USB-Stammjournal stimmt nicht mit dem neuen Abbild überein",
            "el registro de copia de la raíz USB no coincide con la nueva imagen",
            "USB 根目录复制日志与新映像不匹配",
            "لا يتطابق سجل نسخ جذر USB مع الصورة الجديدة",
        ]),
        (
            "usb.copy.root_entry_collision",
            "collisione con un elemento estraneo al manifest USB",
        ) => Some([
            "collision with an entry outside the USB manifest",
            "Kollision mit einem Eintrag außerhalb des USB-Manifests",
            "conflicto con un elemento ajeno al manifiesto USB",
            "与 USB 清单以外的条目冲突",
            "تعارض مع عنصر غير مدرج في بيان USB",
        ]),
        ("usb.copy.root_manifest_unverified", "journal USB root non sicuro") => Some([
            "USB root journal is unsafe",
            "Das USB-Stammjournal ist unsicher",
            "el registro de copia de la raíz USB no es seguro",
            "USB 根目录复制日志不安全",
            "سجل نسخ جذر USB غير آمن",
        ]),
        ("usb.copy.root_manifest_unverified", "journal USB root non verificabile") => Some([
            "USB root journal cannot be verified",
            "Das USB-Stammjournal kann nicht überprüft werden",
            "no se puede verificar el registro de copia de la raíz USB",
            "无法验证 USB 根目录复制日志",
            "تعذر التحقق من سجل نسخ جذر USB",
        ]),
        ("usb.copy.root_manifest_unverified", "journal USB root contiene un path non sicuro") => {
            Some([
                "USB root journal contains an unsafe path",
                "Das USB-Stammjournal enthält einen unsicheren Pfad",
                "el registro de copia de la raíz USB contiene una ruta no segura",
                "USB 根目录复制日志包含不安全的路径",
                "يحتوي سجل نسخ جذر USB على مسار غير آمن",
            ])
        }
        (
            "usb.copy.root_manifest_unverified",
            "link simbolico in un percorso USB dichiarato dal manifest",
        ) => Some([
            "symbolic link in a USB path listed in the manifest",
            "Symbolischer Link in einem im USB-Manifest aufgeführten Pfad",
            "enlace simbólico en una ruta USB declarada en el manifiesto",
            "USB 清单列出的路径中存在符号链接",
            "رابط رمزي في مسار USB مدرج في البيان",
        ]),
        (
            "usb.copy.root_manifest_unverified",
            "un componente del percorso USB non è una directory",
        ) => Some([
            "a USB path component is not a directory",
            "Eine Komponente des USB-Pfads ist kein Verzeichnis",
            "un componente de la ruta USB no es un directorio",
            "USB 路径中的某个组成部分不是目录",
            "أحد مكونات مسار USB ليس مجلدًا",
        ]),
        (
            "usb.copy.root_post_copy_verification_failed",
            "la copia USB alla radice non supera la verifica SHA-256",
        ) => Some([
            "USB copy at the root failed SHA-256 verification",
            "Die USB-Kopie im Stammverzeichnis besteht die SHA-256-Prüfung nicht",
            "la copia USB en la raíz no supera la verificación SHA-256",
            "USB 根目录副本未通过 SHA-256 验证",
            "لم تجتز نسخة USB في الجذر التحقق من SHA-256",
        ]),
        (
            "usb.copy.source_root_must_be_real_directory",
            "la radice dell'immagine sorgente deve essere una directory reale",
        ) => Some([
            "the source image root must be a real directory",
            "Das Stammverzeichnis des Quellabbilds muss ein echtes Verzeichnis sein",
            "la raíz de la imagen de origen debe ser un directorio real",
            "源映像的根目录必须是真实目录",
            "يجب أن يكون جذر الصورة المصدر مجلدًا حقيقيًا",
        ]),
        ("usb.copy.image_size_out_of_range", "dimensione immagine USB fuori intervallo") => Some([
            "USB image size is out of range",
            "USB-Abbildgröße liegt außerhalb des zulässigen Bereichs",
            "el tamaño de la imagen USB está fuera de rango",
            "USB 映像大小超出范围",
            "حجم صورة USB خارج النطاق المسموح",
        ]),
        (
            "usb.copy.source_image_not_directory",
            "l'immagine sorgente non è una directory: {path}",
        ) => Some([
            "source image is not a directory: {path}",
            "Das Quellabbild ist kein Verzeichnis: {path}",
            "la imagen de origen no es un directorio: {path}",
            "源映像不是目录：{path}",
            "الصورة المصدر ليست مجلدًا: {path}",
        ]),
        ("usb.copy.destination_is_symlink", "la destinazione è un link simbolico: {path}") => {
            Some([
                "destination is a symbolic link: {path}",
                "Das Ziel ist ein symbolischer Link: {path}",
                "el destino es un enlace simbólico: {path}",
                "目标是符号链接：{path}",
                "الوجهة رابط رمزي: {path}",
            ])
        }
        (
            "usb.copy.source_destination_overlap",
            "sorgente e destinazione si sovrappongono: {source_path} e {target_path}",
        ) => Some([
            "source and destination overlap: {source_path} and {target_path}",
            "Quelle und Ziel überschneiden sich: {source_path} und {target_path}",
            "el origen y el destino se solapan: {source_path} y {target_path}",
            "源和目标路径重叠：{source_path} 和 {target_path}",
            "يتداخل المصدر والوجهة: {source_path} و{target_path}",
        ]),
        (
            "usb.copy.destination_not_safe_directory",
            "la destinazione esiste e non è una directory sicura: {path}",
        ) => Some([
            "destination exists and is not a safe directory: {path}",
            "Das Ziel existiert und ist kein sicheres Verzeichnis: {path}",
            "el destino existe y no es un directorio seguro: {path}",
            "目标已存在，且不是安全的目录：{path}",
            "الوجهة موجودة وليست مجلدًا آمنًا: {path}",
        ]),
        ("usb.copy.rsync_failed", "rsync non è riuscito (codice {code})") => Some([
            "rsync failed (exit code {code})",
            "rsync ist fehlgeschlagen (Exitcode {code})",
            "falló rsync (código de salida {code})",
            "rsync 失败（退出代码 {code}）",
            "فشل rsync (رمز الخروج {code})",
        ]),
        (
            "usb.copy.rsync_tree_mismatch",
            "rsync ha completato la copia ma l'albero USB non corrisponde alla sorgente",
        ) => Some([
            "rsync completed copying but the USB tree does not match the source",
            "rsync hat den Kopiervorgang abgeschlossen, aber der USB-Verzeichnisbaum stimmt nicht mit der Quelle überein",
            "rsync completó la copia, pero el árbol USB no coincide con el origen",
            "rsync 已完成复制，但 USB 目录树与源不匹配",
            "أكمل rsync النسخ لكن شجرة USB لا تطابق المصدر",
        ]),
        (
            "usb.copy.post_copy_checksum_failed",
            "verifica SHA-256 post-copia non riuscita: {path}",
        ) => Some([
            "post-copy SHA-256 verification failed: {path}",
            "SHA-256-Prüfung nach dem Kopieren fehlgeschlagen: {path}",
            "falló la verificación SHA-256 posterior a la copia: {path}",
            "复制后 SHA-256 验证失败：{path}",
            "فشل التحقق من SHA-256 بعد النسخ: {path}",
        ]),
        (
            "usb.copy.image_symlink_rejected",
            "link simbolico non ammesso nell'immagine: {path_text}",
        ) => Some([
            "symbolic link not allowed in the image: {path_text}",
            "Symbolischer Link im Abbild nicht zulässig: {path_text}",
            "no se permiten enlaces simbólicos en la imagen: {path_text}",
            "映像中不允许符号链接：{path_text}",
            "لا يُسمح بروابط رمزية في الصورة: {path_text}",
        ]),
        (
            "usb.copy.image_file_type_unsupported",
            "tipo file non supportato nell'immagine: {path_text}",
        ) => Some([
            "unsupported file type in the image: {path_text}",
            "Nicht unterstützter Dateityp im Abbild: {path_text}",
            "tipo de archivo no admitido en la imagen: {path_text}",
            "映像中的文件类型不受支持：{path_text}",
            "نوع ملف غير مدعوم في الصورة: {path_text}",
        ]),
        (
            "usb.copy.destination_symlink_rejected",
            "link simbolico non ammesso nella destinazione: {path_text}",
        ) => Some([
            "symbolic link not allowed in the destination: {path_text}",
            "Symbolischer Link im Ziel nicht zulässig: {path_text}",
            "no se permiten enlaces simbólicos en el destino: {path_text}",
            "目标中不允许符号链接：{path_text}",
            "لا يُسمح بروابط رمزية في الوجهة: {path_text}",
        ]),
        (
            "usb.copy.destination_file_type_unsupported",
            "tipo file non supportato nella destinazione: {path_text}",
        ) => Some([
            "unsupported file type in the destination: {path_text}",
            "Nicht unterstützter Dateityp im Ziel: {path_text}",
            "tipo de archivo no admitido en el destino: {path_text}",
            "目标中的文件类型不受支持：{path_text}",
            "نوع ملف غير مدعوم في الوجهة: {path_text}",
        ]),
        (
            "usb.copy.file_directory_collision",
            "file in conflitto con directory sorgente: {path}",
        ) => Some([
            "file conflicts with a source directory: {path}",
            "Datei kollidiert mit einem Quellverzeichnis: {path}",
            "un archivo entra en conflicto con un directorio de origen: {path}",
            "文件与源目录冲突：{path}",
            "يتعارض ملف مع مجلد مصدر: {path}",
        ]),
        (
            "usb.copy.directory_file_collision",
            "directory in conflitto con file sorgente: {path}",
        ) => Some([
            "directory conflicts with a source file: {path}",
            "Verzeichnis kollidiert mit einer Quelldatei: {path}",
            "un directorio entra en conflicto con un archivo de origen: {path}",
            "目录与源文件冲突：{path}",
            "يتعارض مجلد مع ملف مصدر: {path}",
        ]),
        ("usb.copy.root_entry_collision", "percorso file USB non valido") => Some([
            "invalid USB file path",
            "Ungültiger USB-Dateipfad",
            "ruta de archivo USB no válida",
            "USB 文件路径无效",
            "مسار ملف USB غير صالح",
        ]),
        ("usb.copy.checksum_differs_after_copy", "checksum diverso dopo la copia del file USB") => {
            Some([
                "checksum differs after copying the USB file",
                "Prüfsumme nach dem Kopieren der USB-Datei abweichend",
                "la suma de comprobación difiere después de copiar el archivo USB",
                "复制 USB 文件后校验和不一致",
                "اختلف المجموع الاختباري بعد نسخ ملف USB",
            ])
        }
        ("usb.copy.checksum_differs_after_copy", "checksum diverso dopo la copia di {path}") => {
            Some([
                "checksum differs after copying {path}",
                "Prüfsumme nach dem Kopieren von {path} abweichend",
                "la suma de comprobación difiere después de copiar {path}",
                "复制 {path} 后校验和不一致",
                "اختلف المجموع الاختباري بعد نسخ {path}",
            ])
        }
        (
            "usb.copy.destination_overlaps_protected_path",
            "destinazione USB sovrapposta a un percorso protetto: {path_text}",
        ) => Some([
            "USB destination overlaps a protected path: {path_text}",
            "Das USB-Ziel überschneidet sich mit einem geschützten Pfad: {path_text}",
            "el destino USB se solapa con una ruta protegida: {path_text}",
            "USB 目标与受保护路径重叠：{path_text}",
            "تتداخل وجهة USB مع مسار محمي: {path_text}",
        ]),
        (
            "usb.copy.destination_overlaps_source_image",
            "destinazione USB sovrapposta all'immagine sorgente",
        ) => Some([
            "USB destination overlaps the source image",
            "Das USB-Ziel überschneidet sich mit dem Quellabbild",
            "el destino USB se solapa con la imagen de origen",
            "USB 目标与源映像重叠",
            "تتداخل وجهة USB مع الصورة المصدر",
        ]),
        _ => None,
    }
}

pub(super) fn filesystem_templates(id: &str) -> Option<[&'static str; 5]> {
    match id {
        "usb.copy.fs.source_image_unreadable" => Some([
            "source image unreadable {path}: {cause}",
            "Quellabbild nicht lesbar {path}: {cause}",
            "imagen de origen ilegible {path}: {cause}",
            "无法读取源映像 {path}: {cause}",
            "تعذر قراءة الصورة المصدر {path}: {cause}",
        ]),
        "usb.copy.fs.image_file_unreadable" => Some([
            "image file unreadable {path}: {cause}",
            "Abbilddatei nicht lesbar {path}: {cause}",
            "archivo de imagen ilegible {path}: {cause}",
            "无法读取映像文件 {path}: {cause}",
            "تعذر قراءة ملف الصورة {path}: {cause}",
        ]),
        "usb.copy.fs.destination_create_failed" => Some([
            "cannot create destination {path}: {cause}",
            "Ziel kann nicht erstellt werden {path}: {cause}",
            "no se puede crear el destino {path}: {cause}",
            "无法创建目标 {path}: {cause}",
            "تعذر إنشاء الوجهة {path}: {cause}",
        ]),
        "usb.copy.fs.image_directory_create_failed" => Some([
            "cannot create an image directory {path}: {cause}",
            "Abbildverzeichnis kann nicht erstellt werden {path}: {cause}",
            "no se puede crear un directorio de la imagen {path}: {cause}",
            "无法创建映像目录 {path}: {cause}",
            "تعذر إنشاء مجلد للصورة {path}: {cause}",
        ]),
        "usb.copy.fs.destination_directory_create_failed" => Some([
            "cannot create a destination directory {path}: {cause}",
            "Zielverzeichnis kann nicht erstellt werden {path}: {cause}",
            "no se puede crear un directorio de destino {path}: {cause}",
            "无法创建目标目录 {path}: {cause}",
            "تعذر إنشاء مجلد للوجهة {path}: {cause}",
        ]),
        "usb.copy.fs.temporary_copy_file_create_failed" => Some([
            "cannot create temporary copy file {path}: {cause}",
            "Temporäre Kopierdatei kann nicht erstellt werden {path}: {cause}",
            "no se puede crear el archivo temporal de copia {path}: {cause}",
            "无法创建临时复制文件 {path}: {cause}",
            "تعذر إنشاء ملف النسخ المؤقت {path}: {cause}",
        ]),
        "usb.copy.fs.destination_file_replace_failed" => Some([
            "cannot replace destination file {path}: {cause}",
            "Zieldatei kann nicht ersetzt werden {path}: {cause}",
            "no se puede reemplazar el archivo de destino {path}: {cause}",
            "无法替换目标文件 {path}: {cause}",
            "تعذر استبدال ملف الوجهة {path}: {cause}",
        ]),
        "usb.copy.fs.copied_file_finalize_failed" => Some([
            "cannot finalize copied file {path}: {cause}",
            "Kopierte Datei kann nicht fertiggestellt werden {path}: {cause}",
            "no se puede finalizar el archivo copiado {path}: {cause}",
            "无法完成已复制文件的写入 {path}: {cause}",
            "تعذر إتمام الملف المنسوخ {path}: {cause}",
        ]),
        "usb.copy.fs.stale_file_remove_failed" => Some([
            "cannot remove obsolete file {path}: {cause}",
            "Veraltete Datei kann nicht entfernt werden {path}: {cause}",
            "no se puede eliminar un archivo obsoleto {path}: {cause}",
            "无法删除过时文件 {path}: {cause}",
            "تعذر إزالة ملف قديم {path}: {cause}",
        ]),
        "usb.copy.fs.stale_directory_remove_failed" => Some([
            "cannot remove obsolete directory {path}: {cause}",
            "Veraltetes Verzeichnis kann nicht entfernt werden {path}: {cause}",
            "no se puede eliminar un directorio obsoleto {path}: {cause}",
            "无法删除过时目录 {path}: {cause}",
            "تعذر إزالة مجلد قديم {path}: {cause}",
        ]),
        "usb.copy.fs.rsync_start_failed" => Some([
            "failed to start rsync {path}: {cause}",
            "rsync konnte nicht gestartet werden {path}: {cause}",
            "no se pudo iniciar rsync {path}: {cause}",
            "无法启动 rsync {path}: {cause}",
            "تعذر بدء rsync {path}: {cause}",
        ]),
        "usb.copy.fs.rsync_wait_failed" => Some([
            "failed to wait for rsync {path}: {cause}",
            "Warten auf rsync fehlgeschlagen {path}: {cause}",
            "falló la espera de rsync {path}: {cause}",
            "等待 rsync 失败 {path}: {cause}",
            "فشل انتظار rsync {path}: {cause}",
        ]),
        "usb.copy.fs.source_entry_unreadable" => Some([
            "source entry unreadable {path}: {cause}",
            "Quelleintrag nicht lesbar {path}: {cause}",
            "elemento de origen ilegible {path}: {cause}",
            "无法读取源条目 {path}: {cause}",
            "تعذر قراءة عنصر المصدر {path}: {cause}",
        ]),
        "usb.copy.fs.source_entry_type_unreadable" => Some([
            "source entry type unreadable {path}: {cause}",
            "Typ des Quelleintrags nicht lesbar {path}: {cause}",
            "tipo del elemento de origen ilegible {path}: {cause}",
            "无法读取源条目类型 {path}: {cause}",
            "تعذر قراءة نوع عنصر المصدر {path}: {cause}",
        ]),
        "usb.copy.fs.destination_unreadable" => Some([
            "destination unreadable {path}: {cause}",
            "Ziel nicht lesbar {path}: {cause}",
            "destino ilegible {path}: {cause}",
            "无法读取目标 {path}: {cause}",
            "تعذر قراءة الوجهة {path}: {cause}",
        ]),
        "usb.copy.fs.destination_entry_unreadable" => Some([
            "destination entry unreadable {path}: {cause}",
            "Zieleintrag nicht lesbar {path}: {cause}",
            "elemento de destino ilegible {path}: {cause}",
            "无法读取目标条目 {path}: {cause}",
            "تعذر قراءة عنصر الوجهة {path}: {cause}",
        ]),
        "usb.copy.fs.destination_entry_type_unreadable" => Some([
            "destination entry type unreadable {path}: {cause}",
            "Typ des Zieleintrags nicht lesbar {path}: {cause}",
            "tipo del elemento de destino ilegible {path}: {cause}",
            "无法读取目标条目类型 {path}: {cause}",
            "تعذر قراءة نوع عنصر الوجهة {path}: {cause}",
        ]),
        "usb.copy.fs.source_file_unreadable" => Some([
            "source file unreadable {path}: {cause}",
            "Quelldatei nicht lesbar {path}: {cause}",
            "archivo de origen ilegible {path}: {cause}",
            "无法读取源文件 {path}: {cause}",
            "تعذر قراءة ملف المصدر {path}: {cause}",
        ]),
        "usb.copy.fs.file_copy_failed" => Some([
            "file copy failed {path}: {cause}",
            "Kopieren der Datei fehlgeschlagen {path}: {cause}",
            "falló la copia del archivo {path}: {cause}",
            "文件复制失败 {path}: {cause}",
            "فشل نسخ الملف {path}: {cause}",
        ]),
        "usb.copy.fs.temporary_file_write_failed" => Some([
            "temporary file write failed {path}: {cause}",
            "Schreiben der temporären Datei fehlgeschlagen {path}: {cause}",
            "falló la escritura del archivo temporal {path}: {cause}",
            "临时文件写入失败 {path}: {cause}",
            "فشل كتابة الملف المؤقت {path}: {cause}",
        ]),
        "usb.copy.fs.checksum_file_unreadable" => Some([
            "file unreadable for checksum {path}: {cause}",
            "Datei zur Prüfsummenberechnung nicht lesbar {path}: {cause}",
            "archivo ilegible para calcular la suma de comprobación {path}: {cause}",
            "无法读取文件以计算校验和 {path}: {cause}",
            "تعذر قراءة الملف لحساب المجموع الاختباري {path}: {cause}",
        ]),
        "usb.copy.fs.checksum_read_failed" => Some([
            "checksum read failed {path}: {cause}",
            "Lesen der Prüfsumme fehlgeschlagen {path}: {cause}",
            "falló la lectura de la suma de comprobación {path}: {cause}",
            "校验和读取失败 {path}: {cause}",
            "فشل قراءة المجموع الاختباري {path}: {cause}",
        ]),
        "usb.copy.fs.destination_resolve_failed" => Some([
            "cannot resolve destination {path}: {cause}",
            "Ziel kann nicht aufgelöst werden {path}: {cause}",
            "no se puede resolver el destino {path}: {cause}",
            "无法解析目标路径 {path}: {cause}",
            "تعذر تحديد مسار الوجهة {path}: {cause}",
        ]),
        "usb.copy.fs.current_directory_unreadable" => Some([
            "current directory unreadable {path}: {cause}",
            "Aktuelles Verzeichnis nicht lesbar {path}: {cause}",
            "directorio actual ilegible {path}: {cause}",
            "无法读取当前目录 {path}: {cause}",
            "تعذر قراءة المجلد الحالي {path}: {cause}",
        ]),
        "usb.copy.fs.root_artifact_unreadable" => Some([
            "USB root artifact declared in the manifest is unreadable {path}: {cause}",
            "Im Manifest aufgeführte USB-Stammdatei nicht lesbar {path}: {cause}",
            "El artefacto de la raíz USB declarado en el manifiesto no se puede leer {path}: {cause}",
            "无法读取清单中声明的 USB 根目录文件 {path}: {cause}",
            "ملف جذر USB المدرج في البيان غير قابل للقراءة {path}: {cause}",
        ]),
        "usb.copy.fs.unsafe_directory_unreadable" => Some([
            "USB directory is unsafe or unreadable {path}: {cause}",
            "USB-Verzeichnis unsicher oder nicht lesbar {path}: {cause}",
            "El directorio USB no es seguro o no se puede leer {path}: {cause}",
            "USB 目录不安全或无法读取 {path}: {cause}",
            "مجلد USB غير آمن أو غير قابل للقراءة {path}: {cause}",
        ]),
        "usb.copy.fs.temporary_file_unreadable" => Some([
            "Temporary file is unreadable {path}: {cause}",
            "Temporäre Datei nicht lesbar {path}: {cause}",
            "El archivo temporal no se puede leer {path}: {cause}",
            "无法读取临时文件 {path}: {cause}",
            "الملف المؤقت غير قابل للقراءة {path}: {cause}",
        ]),
        "usb.copy.fs.temporary_file_reopen_failed" => Some([
            "Could not reopen the temporary file for reading {path}: {cause}",
            "Temporäre Datei konnte nicht erneut zum Lesen geöffnet werden {path}: {cause}",
            "No se pudo volver a abrir el archivo temporal para leerlo {path}: {cause}",
            "无法重新打开临时文件进行读取 {path}: {cause}",
            "تعذّرت إعادة فتح الملف المؤقت للقراءة {path}: {cause}",
        ]),
        "usb.copy.fs.temporary_file_unwritable" => Some([
            "Temporary file is not writable {path}: {cause}",
            "Temporäre Datei nicht schreibbar {path}: {cause}",
            "No se puede escribir en el archivo temporal {path}: {cause}",
            "临时文件不可写 {path}: {cause}",
            "الملف المؤقت غير قابل للكتابة {path}: {cause}",
        ]),
        "usb.copy.fs.usb_directory_create_failed" => Some([
            "Could not create USB directory {path}: {cause}",
            "USB-Verzeichnis konnte nicht erstellt werden {path}: {cause}",
            "No se pudo crear el directorio USB {path}: {cause}",
            "无法创建 USB 目录 {path}: {cause}",
            "تعذّر إنشاء مجلد USB {path}: {cause}",
        ]),
        "usb.copy.fs.completed_journal_remove_failed" => Some([
            "Could not remove the completed USB journal {path}: {cause}",
            "Abgeschlossenes USB-Journal konnte nicht entfernt werden {path}: {cause}",
            "No se pudo eliminar el registro USB completado {path}: {cause}",
            "无法删除已完成的 USB 日志 {path}: {cause}",
            "تعذّر حذف سجل USB المكتمل {path}: {cause}",
        ]),
        "usb.copy.fs.previous_image_remove_failed" => Some([
            "Could not remove the previous SaniKey image {path}: {cause}",
            "Vorheriges SaniKey-Abbild konnte nicht entfernt werden {path}: {cause}",
            "No se pudo eliminar la imagen anterior de SaniKey {path}: {cause}",
            "无法删除旧的 SaniKey 映像 {path}: {cause}",
            "تعذّر حذف صورة SaniKey السابقة {path}: {cause}",
        ]),
        "usb.copy.fs.stale_artifact_remove_failed" => Some([
            "Could not remove an obsolete USB artifact {path}: {cause}",
            "Veraltete USB-Datei konnte nicht entfernt werden {path}: {cause}",
            "No se pudo eliminar un artefacto USB obsoleto {path}: {cause}",
            "无法删除过时的 USB 文件 {path}: {cause}",
            "تعذّر حذف ملف USB متقادم {path}: {cause}",
        ]),
        "usb.copy.fs.root_journal_unreadable" => Some([
            "USB root journal is unreadable {path}: {cause}",
            "USB-Stammjournal nicht lesbar {path}: {cause}",
            "El registro de la raíz USB no se puede leer {path}: {cause}",
            "无法读取 USB 根目录日志 {path}: {cause}",
            "سجل جذر USB غير قابل للقراءة {path}: {cause}",
        ]),
        "usb.copy.fs.root_manifest_unreadable" => Some([
            "USB root manifest is unreadable {path}: {cause}",
            "USB-Stammmanifest nicht lesbar {path}: {cause}",
            "El manifiesto de la raíz USB no se puede leer {path}: {cause}",
            "无法读取 USB 根目录清单 {path}: {cause}",
            "بيان جذر USB غير قابل للقراءة {path}: {cause}",
        ]),
        "usb.copy.fs.manifest_path_unreadable" => Some([
            "USB path declared in the manifest is unreadable {path}: {cause}",
            "Im Manifest aufgeführter USB-Pfad nicht lesbar {path}: {cause}",
            "La ruta USB declarada en el manifiesto no se puede leer {path}: {cause}",
            "无法读取清单中声明的 USB 路径 {path}: {cause}",
            "مسار USB المدرج في البيان غير قابل للقراءة {path}: {cause}",
        ]),
        "usb.copy.fs.root_journal_write_failed" => Some([
            "Could not write USB root journal {path}: {cause}",
            "USB-Stammjournal konnte nicht geschrieben werden {path}: {cause}",
            "No se pudo escribir el registro de la raíz USB {path}: {cause}",
            "无法写入 USB 根目录日志 {path}: {cause}",
            "تعذّرت كتابة سجل جذر USB {path}: {cause}",
        ]),
        "usb.copy.fs.root_journal_serialization_failed" => Some([
            "Could not serialize USB root journal {path}: {cause}",
            "USB-Stammjournal konnte nicht serialisiert werden {path}: {cause}",
            "No se pudo serializar el registro de la raíz USB {path}: {cause}",
            "无法序列化 USB 根目录日志 {path}: {cause}",
            "تعذّر تسلسل سجل جذر USB {path}: {cause}",
        ]),
        "usb.copy.fs.volume_unreadable" => Some([
            "USB volume is unreadable {path}: {cause}",
            "USB-Datenträger nicht lesbar {path}: {cause}",
            "El volumen USB no se puede leer {path}: {cause}",
            "无法读取 USB 卷 {path}: {cause}",
            "وحدة تخزين USB غير قابلة للقراءة {path}: {cause}",
        ]),
        _ => None,
    }
}
