//! 显式的简体中文桌面界面翻译。

#[must_use]
pub(crate) fn lookup(italian: &str) -> Option<&'static str> {
    Some(match italian {
        "Salva e riprendi conserverà lo stato verificabile nella directory locale privata di SaniKey-ng." => {
            "保存并恢复会将可验证状态保存在 SaniKey-ng 的本地私有目录中。"
        }
        "Sfondo schermate" => "界面背景",
        "Sfondo campi" => "字段背景",
        "Colore principale" => "强调色",
        "Cartella log" => "日志文件夹",
        "Aprire un profilo account per iniziare" => "打开账户配置以开始使用",
        "Registrazione log per questa sessione" => "记录本次会话日志",
        "Stato: attiva" => "状态：已启用",
        "Stato: non attiva" => "状态：未启用",
        "Avvia una nuova registrazione" => "开始新的日志记录",
        "Registra eventi operativi senza testo privato della GUI." => {
            "记录操作事件，不记录界面中的私密文本。"
        }
        "Riferimenti farmaceutici AIFA" => "AIFA 药品参考资料",
        "FI locale" => "本地患者用药说明",
        "RCP locale" => "本地产品特性概要",
        "disponibile" => "可用",
        "assente" => "缺失",
        "Data download" => "下载日期",
        "non registrata" => "未记录",
        "nessun documento locale" => "没有本地文档",
        "Conflitti rilevati: {conflicts}" => "发现冲突：{conflicts}",
        "Importa/aggiorna osservazioni e rileva conflitti" => "导入或更新观察记录并检测冲突",
        "Importazione delle osservazioni e rilevamento dei conflitti…" => {
            "正在导入观察记录并检测冲突…"
        }
        "Strategia di copia USB" => "USB 复制策略",
        "Salva" => "保存",
        "Annulla" => "取消",
        "Chiudi" => "关闭",
        "Configurazione" => "设置",
        "Guida all'uso" => "使用指南",
        "Informazioni" => "关于",
        "Cerca" => "搜索",
        "Copia" => "复制",
        "Conferma" => "确认",
        "Persone" => "人员",
        "Farmaci" => "药品",
        "Osservazioni" => "观察记录",
        "Documenti" => "文档",
        "Nessun documento disponibile." => "没有可用文档。",
        "Nessuna misurazione disponibile." => "没有可用测量值。",
        "Errore" => "错误",
        "Attenzione" => "注意",
        "Predefinito" => "默认",
        "Abilitato" => "已启用",
        "Disabilitato" => "已停用",
        "non indicato" => "未指定",
        "non indicata" => "未指定",
        "Annullamento richiesto; attendo il punto sicuro." => "已请求取消；正在等待安全点。",
        "Annulla dopo la persona corrente" => "当前人员处理完成后取消",
        "Apri profilo… (Ctrl+O)" => "打开配置文件… (Ctrl+O)",
        "Attendi la fine dell'operazione in corso per continuare con USB." => {
            "请等待当前操作结束后继续使用 USB。"
        }
        "Attendi la fine dell'operazione in corso." => "请等待当前操作结束。",
        "Attendo la fine dell'operazione prima di iniziare una nuova sessione." => {
            "等待当前操作结束后再开始新会话。"
        }
        "Avvia build incrementale" => "启动增量构建",
        "Build annullata al punto sicuro." => "已在安全点取消构建。",
        "Build in corso; l'annullamento viene applicato al termine della persona corrente." => {
            "正在构建；当前人员处理完成后将取消。"
        }
        "Carattere interfaccia" => "界面字体",
        "Caricamento dei farmaci e dei riferimenti AIFA…" => "正在加载药品和 AIFA 参考资料…",
        "Chiudi senza aggiornare il log" => "关闭而不更新日志",
        "Chiusura autorizzata senza aggiornamento completo del log." => {
            "已允许关闭，但日志尚未完全更新。"
        }
        "Chiusura forzata; l'operazione attiva potrebbe non aver completato i propri artefatti." => {
            "强制关闭；当前操作可能尚未完成其产物。"
        }
        "Chiusura in attesa: annullamento richiesto al worker; attendo il completamento." => {
            "等待关闭：已向工作线程请求取消，正在等待其完成。"
        }
        "Completa le build selezionate prima di preparare un'immagine USB." => {
            "请先完成所选构建，再准备 USB 映像。"
        }
        "Completa tutte le build selezionate prima di preparare l'immagine USB." => {
            "请先完成所有所选构建，再准备 USB 映像。"
        }
        "Completa tutte le build selezionate prima di preparare un'immagine USB." => {
            "请先完成所有所选构建，再准备 USB 映像。"
        }
        "Completa tutti i percorsi delle persone selezionate prima del preflight." => {
            "预检前请补全所有已选人员的路径。"
        }
        "Completa un preflight prima della build." => "构建前请先完成预检。",
        "Completa un preflight prima della revisione AIFA." => "检查 AIFA 前请先完成预检。",
        "Completa un preflight prima di importare le osservazioni." => {
            "导入观察记录前请先完成预检。"
        }
        "Conferma candidato e verifica FI/RCP" => "确认候选项并验证说明书/产品特性概要",
        "Conferma il volume selezionato prima di avviare la copia." => "开始复制前请确认所选卷。",
        "Conferma nuova sessione" => "确认新会话",
        "Conferma stato non AIFA" => "确认非 AIFA 状态",
        "Confermo che il volume mostrato è quello corretto e autorizzo l'aggiornamento dei file SaniKey nella sua radice." => {
            "我确认显示的卷正确，并授权更新其根目录中的 SaniKey 文件。"
        }
        "Confermo di voler registrare contenuti privati per questa sessione." => {
            "我确认要记录本次会话中的私密内容。"
        }
        "Confermo l'avvio di una nuova registrazione e la creazione di un nuovo file." => {
            "我确认开始新的日志记录并创建新文件。"
        }
        "Copia annullata; il target può essere parziale e può essere riallineato ripetendo la copia." => {
            "复制已取消；目标可能不完整，可重新复制以同步。"
        }
        "Copia, verifica e mostra il risultato" => "复制、验证并显示结果",
        "Dati locali del medicinale" => "本地药品数据",
        "Destinazione build" => "构建目标",
        "Disattiva" => "停用",
        "Editor iniziale" => "初始编辑器",
        "Escludi il punto {id}" => "排除点 {id}",
        "Esterno" => "外部",
        "Export USB Linux" => "Linux USB 导出",
        "File TOML degli account. I percorsi relativi sono risolti rispetto alla base del profilo." => {
            "账户 TOML 文件。相对路径以配置文件基目录为基准解析。"
        }
        "File della sessione" => "会话文件",
        "Filesystem: {} · UUID: {} · liberi: {} byte" => {
            "文件系统：{} · UUID：{} · 可用：{} 字节"
        }
        "Forma" => "形式",
        "Guida completa" => "完整指南",
        "Guidato" => "向导模式",
        "I percorsi o la selezione della sessione sono cambiati. Salva o scarta le bozze prima di aggiornare il contesto." => {
            "路径或会话选择已更改。更新上下文前请保存或放弃草稿。"
        }
        "I punti selezionati saranno esclusi dalle serie di osservazioni della build. Le versioni originali restano immutate; la stessa misura può comparire in altri punti derivati, nei documenti originali e nei report di estrazione." => {
            "所选点将从构建的观察序列中排除。原始版本保持不变；同一测量值仍可能出现在其他派生点、原始文档和提取报告中。"
        }
        "Il colore principale ha poco contrasto con lo sfondo: titoli e collegamenti potrebbero essere poco leggibili." => {
            "主色与背景对比度较低，标题和链接可能难以阅读。"
        }
        "Il contrasto fra testo e sfondo dei campi è basso." => "字段文字与背景的对比度较低。",
        "Il contrasto fra testo e sfondo è basso: il testo potrebbe essere difficile da leggere." => {
            "文字与背景的对比度较低，文字可能难以阅读。"
        }
        "Il preflight è già disponibile qui sotto; modifica la selezione o ripetilo." => {
            "下方已有预检结果；请更改选择或重新运行预检。"
        }
        "Il profilo o il dizionario sono cambiati esternamente. Salva le bozze e ricarica il contesto prima di applicare altre modifiche." => {
            "配置文件或词典已在外部更改。应用其他更改前请保存草稿并重新加载上下文。"
        }
        "Il salvataggio della seduta non supera la verifica; risultati e selezioni non sono stati ripristinati." => {
            "会话保存未通过验证；结果和选择未恢复。"
        }
        "Il worker del salvataggio si è interrotto; nessuno stato è stato dichiarato salvato." => {
            "保存工作线程已中断；未将任何状态报告为已保存。"
        }
        "Importa o aggiorna le osservazioni prima della build; i metadati curati restano invariati." => {
            "构建前请导入或更新观察记录；已整理的元数据保持不变。"
        }
        "Indica il programma per usare l'editor esterno." => "指定要用于外部编辑器的程序。",
        "Inserisci il testo per la ricerca manuale." => "输入手动搜索文本。",
        "Inserisci un testo per la ricerca manuale AIFA." => "输入用于 AIFA 手动搜索的文本。",
        "L'importazione delle osservazioni è riuscita; la successiva build ha rilevato un errore distinto. Consulta i dettagli nella scheda Build." => {
            "观察记录导入成功；后续构建发现了另一个错误。请在“构建”页查看详情。"
        }
        "La copia sostituisce i file SaniKey nella radice del volume e rimuove gli artefatti SaniKey obsoleti. Gli altri file del volume restano intatti." => {
            "复制会替换卷根目录中的 SaniKey 文件并移除过时的 SaniKey 产物；卷中的其他文件保持不变。"
        }
        "La preparazione e la copia USB del desktop sono disponibili su Linux." => {
            "桌面版的 USB 准备和复制功能仅在 Linux 上可用。"
        }
        "La strategia di copia USB configurata non è valida." => "配置的 USB 复制策略无效。",
        "Le ricerche online vengono eseguite fuori dalla finestra. Il riferimento si salva solo dopo conferma e verifica di FI e RCP." => {
            "在线搜索在窗口外执行。只有确认并验证说明书和产品特性概要后才会保存参考资料。"
        }
        "Le scelte di questa schermata non modificano il file del profilo." => {
            "此屏幕上的选择不会修改配置文件。"
        }
        "Le scelte e i risultati della sessione saranno azzerati. I file salvati non saranno cancellati; eventuali bozze non salvate andranno perse." => {
            "会清除会话选择和结果。已保存文件不会删除；未保存的草稿将丢失。"
        }
        "Lettura del filesystem e dello spazio libero del volume…" => {
            "正在读取文件系统和卷的可用空间…"
        }
        "Licenza del carattere incorporato" => "内置字体许可证",
        "Licenza del programma" => "程序许可证",
        "Modifica selezione" => "更改选择",
        "Modifiche non salvate" => "未保存的更改",
        "Nessun candidato da confermare." => "没有可确认的候选项。",
        "Operazione interrotta senza esito; controlla gli artefatti e ripeti la build incrementale." => {
            "操作中断且未产生结果；请检查产物并重试增量构建。"
        }
        "Per avviare il preflight, carica prima un profilo nella scheda Profilo." => {
            "要启动预检，请先在“配置文件”页加载配置文件。"
        }
        "Per creare o modificare il file dei profili usa la scheda Configurazione." => {
            "请使用“设置”页创建或修改配置文件。"
        }
        "Persona per dizionari e regole" => "词典和规则对应的人员",
        "Preparazione e validazione dell'immagine USB multi-persona…" => {
            "正在准备并验证多人员 USB 映像…"
        }
        "Profilo account" => "账户配置文件",
        "Programma editor esterno (senza argomenti)" => "外部编辑器程序（不含参数）",
        "Punti esclusi dalle serie di osservazioni: {count}. La stessa misura può comparire in altri punti derivati, nei documenti originali e nei report di estrazione." => {
            "从观察序列中排除的点：{count}。同一测量值可能出现在其他派生点、原始文档和提取报告中。"
        }
        "Può includere dati privati. La copertura delle funzioni è progressiva e il log può avere omissioni." => {
            "可能包含私密数据。功能覆盖率逐步提高，日志可能有所遗漏。"
        }
        "Può registrare dati sanitari, percorsi e altro testo privato mostrato nella GUI." => {
            "可能记录健康数据、路径及界面中显示的其他私密文本。"
        }
        "Ricarica impostazioni salvate" => "重新加载已保存的设置",
        "Ricarica profilo e contesto" => "重新加载配置文件和上下文",
        "Ricerca manuale" => "手动搜索",
        "Rifai preflight" => "重新运行预检",
        "Rivedi i documenti duplicati" => "检查重复文档",
        "Salva le altre bozze prima di ricaricare il profilo." => {
            "重新加载配置文件前请先保存其他草稿。"
        }
        "Salva le bozze modificate nella scheda Configurazione prima di cambiare profilo." => {
            "切换配置文件前，请先保存“设置”页中已修改的草稿。"
        }
        "Salva o scarta le bozze modificate nella scheda Configurazione prima di chiudere." => {
            "关闭前请保存或放弃“设置”页中已修改的草稿。"
        }
        "Salva o scarta le bozze nella scheda Configurazione prima di salvare la seduta; il testo non salvato non viene incluso." => {
            "保存会话前请保存或放弃“设置”页中的草稿；未保存文本不会包含在会话中。"
        }
        "Scarta le modifiche non salvate alle impostazioni GUI." => "放弃对界面设置的未保存更改。",
        "Scegli e conferma un volume Linux per poter copiare l'immagine." => {
            "请选择并确认一个 Linux 卷，以便复制映像。"
        }
        "Scegli programma…" => "选择程序…",
        "Scegli un file account nella scheda Profilo per iniziare a modificare la configurazione." => {
            "请在“配置文件”页选择账户文件以开始编辑设置。"
        }
        "Scegli un programma" => "选择程序",
        "Scegli volume Linux…" => "选择 Linux 卷…",
        "Scegli…" => "选择…",
        "Se FI o RCP non sono disponibili, riprova più tardi confermando nuovamente il candidato." => {
            "如果说明书或产品特性概要不可用，请稍后重新确认候选项并重试。"
        }
        "Seduta salvata in modo privato; puoi riprenderla al prossimo avvio." => {
            "会话已私密保存；下次启动时可继续。"
        }
        "Seleziona almeno una persona per avviare il preflight." => "请至少选择一人以启动预检。",
        "Seleziona almeno una persona prima di avviare la build." => "启动构建前请至少选择一人。",
        "Seleziona almeno una persona prima di importare le osservazioni." => {
            "导入观察记录前请至少选择一人。"
        }
        "Seleziona almeno una persona prima di importare." => "导入前请至少选择一人。",
        "Seleziona almeno una persona prima di rivedere i farmaci AIFA." => {
            "检查 AIFA 药品前请至少选择一人。"
        }
        "Stato registrato: non applicabile ad AIFA." => "记录状态：不适用于 AIFA。",
        "Su sistemi non Unix l'accesso ai log dipende dalle ACL ereditate, non verificate dalla GUI." => {
            "在非 Unix 系统上，日志访问取决于继承的 ACL，界面不会验证这些 ACL。"
        }
        "Su Windows la ripresa della seduta è disabilitata perché le ACL della directory di stato non sono verificate da SaniKey." => {
            "在 Windows 上，因 SaniKey 不会验证状态目录的 ACL，会话恢复功能已禁用。"
        }
        "Durante la copia, nessun altro processo deve modificare il volume." => {
            "复制期间，其他进程不得修改该卷。"
        }
        "Durante la build, non modificare il profilo, i documenti o i file di configurazione e sfondo; le modifiche rilevate fanno scartare il risultato." => {
            "构建期间请勿修改配置文件、文档、参数文件或背景图像；检测到更改时，构建结果将被丢弃。"
        }
        "Ricarica il profilo prima di avviare la build." => "开始构建前请重新加载配置文件。",
        "Elaborazione" => "处理",
        "Chiavetta" => "USB 设备",
        "Preflight" => "预检",
        "Aiuto" => "帮助",
        "Guida" => "指南",
        "Preflight obbligatorio" => "必须完成预检",
        "Completa questo controllo prima di avviare AIFA o Build." => {
            "启动 AIFA 或构建前，请先完成此检查。"
        }
        "Con rsync-preferred si usa rsync se disponibile e la verifica riesce; altrimenti si usa il metodo portabile." => {
            "选择 rsync-preferred 时，如果 rsync 可用且验证成功，则使用 rsync；否则使用便携式方法。"
        }
        "Salva seduta e chiudi" => "保存会话并退出",
        "Verifica del salvataggio della seduta in corso…" => "正在验证会话保存…",
        "Visualizza riepilogo in sola lettura" => "以只读方式查看摘要",
        "Apri un profilo prima di salvare la seduta." => "保存会话前请先打开配置文件。",
        "Attendi la conclusione dell’operazione attiva prima di salvare la seduta." => {
            "请等待当前操作完成后再保存会话。"
        }
        "Applica mostra in anteprima colori, caratteri e lingua senza salvarli. Salva impostazioni GUI conserva le modifiche." => {
            "“应用”会预览所选颜色、字体和语言，但不会保存。“保存界面设置”会保留这些更改。"
        }
        "Conferma esplicitamente la destinazione prima della copia." => {
            "复制前请明确确认目标位置。"
        }
        "Configurazione della GUI" => "界面设置",
        "Confronta i dati locali con quelli del candidato AIFA; verifica le differenze prima di confermare." => {
            "请将本地数据与 AIFA 候选项进行比较，并在确认前检查差异。"
        }
        "Continua ad attendere" => "继续等待",
        "Controlla preflight e anomalie" => "检查预检结果和异常",
        "Controllo dei conflitti tra osservazioni…" => "正在检查观察记录之间的冲突…",
        "Controllo privacy, metadati, documenti e duplicati…" => {
            "正在检查隐私、元数据、文档和重复项…"
        }
        "Copia USB in corso; verifica finale in attesa…" => "正在复制到 USB；等待最终验证…",
        "Copia completata e immagine USB validata sul volume." => {
            "复制完成，USB 映像已在卷上验证。"
        }
        "Dimensione carattere editor" => "编辑器字体大小",
        "Dimensione carattere interfaccia" => "界面字体大小",
        "Esci" => "退出",
        "Esci da SaniKey" => "退出 SaniKey",
        "Evento terminale inatteso." => "出现意外的终止事件。",
        "File temporaneo della sessione, visualizzato in sola lettura." => {
            "会话临时文件，以只读方式显示。"
        }
        "I percorsi relativi digitati sono risolti rispetto alla base del profilo." => {
            "输入的相对路径以配置文件的基目录为基准解析。"
        }
        "Includi questa persona" => "包含此人员",
        "Lingua dell'interfaccia" => "界面语言",
        "Nessuna persona selezionata: selezionane almeno una." => "未选择人员：请至少选择一人。",
        "Profilo non caricato." => "未加载配置文件。",
        "Programmi installati" => "已安装的程序",
        "Registrazione" => "日志记录",
        "Registrazione interrotta o incompleta; verifica il file di log." => {
            "日志记录已中断或不完整；请检查日志文件。"
        }
        "Risultato importazione osservazioni" => "观察记录导入结果",
        "Salva impostazioni GUI" => "保存界面设置",
        "Salvataggio privato della seduta in corso…" => "正在私密保存会话…",
        "SaniKey" => "SaniKey-ng",
        "AIFA" => "AIFA",
        "Apri la guida completa" => "打开完整指南",
        "Build" => "构建",
        "Build completata." => "构建完成。",
        "Carica un profilo per scegliere le cartelle e avviare i flussi." => {
            "加载配置文件以选择文件夹并启动工作流。"
        }
        "Cerca nome e principio attivo" => "搜索名称和有效成分",
        "Cerca testo" => "搜索文本",
        "Importa/aggiorna osservazioni" => "导入或更新观察记录",
        "Impostazioni salvate" => "设置已保存",
        "Nessun duplicato rilevato." => "未发现重复项。",
        "Nuova sessione" => "新会话",
        "Percorso immagine:" => "映像路径：",
        "Prepara e valida immagine USB" => "准备并验证 USB 映像",
        "Profilo" => "配置文件",
        "Riepilogo preflight" => "预检摘要",
        "Rivedi riferimenti AIFA" => "检查 AIFA 参考资料",
        "TOML avanzato" => "高级 TOML",
        "USB" => "USB",
        "Aggiungi" => "添加",
        "Aggiungi elemento" => "添加项目",
        "Aggiungi file" => "添加文件",
        "Aggiungi record vuoto" => "添加空记录",
        "Aggiungi voce" => "添加条目",
        "Applica" => "应用",
        "Tutti" => "所有人员",
        "Scegli una persona e un file. Per i file comuni a più persone, scegli Tutti." => {
            "选择人员和文件。对于多人共用的文件，请选择“所有人员”。"
        }
        "Seleziona una persona" => "选择人员",
        "Persona" => "人员",
        "Apri file selezionato" => "打开所选文件",
        "Apri file con editor esterno" => "用外部编辑器打开文件",
        "Seleziona un file disponibile." => "请选择可用文件。",
        "Configura prima un editor esterno nelle preferenze." => "请先在偏好设置中配置外部编辑器。",
        "Nessun file modificabile disponibile per questa selezione." => "此选择没有可编辑文件。",
        "Traccia" => "日志",
        "Preferenze" => "偏好设置",
        "Ripristino default" => "恢复默认设置",
        "Contenuto TOML avanzato" => "高级 TOML 内容",
        "Crea dizionario vuoto" => "创建空词典",
        "Data e ora" => "日期和时间",
        "Data/ora" => "日期/时间",
        "Editor esterno" => "外部编辑器",
        "Editor guidato" => "引导式编辑器",
        "Elenco" => "列表",
        "File condivisi o misti" => "共享或混合文件",
        "File da modificare" => "要编辑的文件",
        "File della persona" => "人员文件",
        "File globali" => "全局文件",
        "Importa modifiche dall'editor" => "从编辑器导入更改",
        "Intero" => "整数",
        "Modifica del file" => "编辑文件",
        "Nuova chiave" => "新键",
        "Nuovo campo" => "新字段",
        "Nuovo file punti osservazioni" => "新观察点文件",
        "Percorso TOML" => "TOML 路径",
        "Numero" => "数字",
        "Numero decimale" => "小数",
        "Aiuto per {full_path}" => "{full_path} 帮助",
        "Apri editor esterno" => "打开外部编辑器",
        "Apri editor esterno (predefinito)" => "打开外部编辑器（默认）",
        "Apri l'aiuto per questo campo" => "打开此字段的帮助",
        "Chiudere la sessione rimuove il file temporaneo e non termina il processo." => {
            "关闭会话会删除临时文件，但不会终止进程。"
        }
        "Chiudi sessione editor" => "关闭编辑器会话",
        "Codice di uscita dell'editor: {code}." => "编辑器退出代码：{code}。",
        "Completa o correggi i campi numerici e data/ora incompleti. Puoi usare «Scarta modifiche in memoria» per eliminarli." => {
            "请补全或更正不完整的数字和日期/时间字段。可使用“放弃内存中的更改”将其删除。"
        }
        "Configurazione applicata. Ricaricare il profilo prima di continuare." => {
            "设置已应用。继续前请重新加载配置文件。"
        }
        "Controllo preliminare valido; la verifica completa viene eseguita all'applicazione." => {
            "初步检查通过；应用时会执行完整验证。"
        }
        "Crea cartella metadata privata" => "创建私有元数据文件夹",
        "Editor guidato non disponibile con sintassi non valida." => {
            "语法无效时无法使用引导式编辑器。"
        }
        "File generato: una successiva importazione può sovrascrivere le modifiche." => {
            "生成的文件：后续导入可能会覆盖更改。"
        }
        "Il file attivo è cambiato dall'apertura. La bozza resta invariata. Ricaricare la base mantiene la bozza senza unione automatica; applicandola, sostituirà le modifiche esterne." => {
            "活动文件自打开后已更改。草稿保持不变。重新加载基础文件会保留草稿且不自动合并；应用草稿将替换外部更改。"
        }
        "Il nome del dizionario deve iniziare con dizionario- e terminare con .toml." => {
            "词典名称必须以 dizionario- 开头并以 .toml 结尾。"
        }
        "Il profilo non configura un dizionario di ricerca: la ricerca usa le espansioni predefinite." => {
            "配置文件未设置搜索词典；搜索将使用默认扩展词。"
        }
        "La base account o il dizionario è stata ricaricata. Ricarica il profilo e il contesto prima di applicare file dipendenti." => {
            "账户基础文件或词典已重新加载。应用依赖文件前请重新加载配置文件和上下文。"
        }
        "Le modifiche ai file attivi sono disabilitate mentre un'operazione è in corso." => {
            "操作进行期间，活动文件的更改已禁用。"
        }
        "Modifica i valori e le voci mantenendo invariati i byte delle altre sezioni." => {
            "编辑值和条目，同时保持其他部分的字节不变。"
        }
        "Modifica la bozza privata nell'editor esterno, salvala e poi importa esplicitamente le modifiche." => {
            "在外部编辑器中修改并保存私密草稿，然后明确导入更改。"
        }
        "Nessun documento di configurazione modificabile è stato trovato." => {
            "未找到可编辑的配置文件。"
        }
        "Conferma eliminazione file" => "确认删除文件",
        "Il file selezionato sarà eliminato definitivamente. Verifica ambito e percorso prima di confermare." => {
            "选中的文件将被永久删除。确认前请检查范围和路径。"
        }
        "Elimina il file selezionato" => "删除选中的文件",
        "Salva tutte le bozze modificate" => "保存所有已修改的草稿",
        "Nuovo dizionario nella cartella metadata" => "在元数据文件夹中新建词典",
        "Usa un nome .toml con lettere, numeri, trattini o underscore." => {
            "请使用包含字母、数字、连字符或下划线的 .toml 名称。"
        }
        "Scelta del file" => "文件选择",
        "Seleziona un file" => "选择文件",
        "Salva la bozza o scarta le modifiche prima di scegliere un altro file." => {
            "选择其他文件前请保存草稿或放弃更改。"
        }
        "Crea file vuoto selezionato" => "创建选中的空文件",
        "Salva bozza privata" => "保存私密草稿",
        "Ripristina bozza" => "恢复草稿",
        "Scarta modifiche in memoria" => "放弃内存中的更改",
        "Scarta bozza salvata" => "放弃已保存的草稿",
        "Elimina file selezionato…" => "删除选中的文件…",
        "Ricarica base mantenendo la bozza" => "重新加载基础文件并保留草稿",
        "Un altro file da cui dipendono queste regole è cambiato. Aprilo e ricarica la base mantenendo la bozza prima di applicare." => {
            "这些规则所依赖的另一个文件已更改。应用前请打开它并重新加载基础文件，同时保留草稿。"
        }
        "Un file di contesto non è più verificabile. Riaprire il profilo prima di applicare." => {
            "上下文文件已无法验证。应用前请重新打开配置文件。"
        }
        "Salva o scarta le bozze degli altri documenti prima di applicare e ricaricare il profilo." => {
            "应用并重新加载配置文件前，请保存或放弃其他文档的草稿。"
        }
        "Salva la bozza corrente oppure scarta le modifiche in memoria prima di ripristinare quella salvata." => {
            "恢复已保存的草稿前，请保存当前草稿或放弃内存中的更改。"
        }
        "Nessuna bozza salvata da ripristinare o scartare." => "没有可恢复或放弃的已保存草稿。",
        "Sintassi TOML non valida{location}. L'editor guidato è disattivato finché la bozza non è corretta." => {
            "TOML 语法无效{location}。草稿修正前无法使用引导式编辑器。"
        }
        "Sintassi e validazione semantica valide." => "语法和语义验证均有效。",
        "Rimuovi sezione" => "移除部分",
        "Rimuovi voce" => "移除条目",
        "nome" => "名称",
        "Sezione {path}" => "部分 {path}",
        "Rimuovi record" => "移除记录",
        "Rimuovi elemento" => "移除元素",
        "Testo" => "文本",
        "Sì/No" => "是/否",
        "Tabella" => "表格",
        "Valore" => "值",
        "Verrà creata una struttura vuota da compilare qui sotto." => {
            "将在下方创建一个空结构供填写。"
        }
        "Rimuovi campo" => "移除字段",
        "Tipo" => "类型",
        "File selezionato: {name}" => "选中的文件：{name}",
        "Dizionario creato: {path}. Collega questo percorso nel file Account e applica il profilo." => {
            "词典已创建：{path}。请在 Account 文件中关联此路径并应用配置文件。"
        }
        "Creazione dizionario fallita: {error}" => "创建词典失败：{error}",
        "Punti osservazioni · {name}" => "观察点 · {name}",
        "Metadati · {label}" => "元数据 · {label}",
        "Conferma l'avviso e digita l'identificatore completo del dispositivo." => {
            "请确认警告并输入完整的设备标识符。"
        }
        "Formattazione USB in corso; le fasi completate saranno indicate in caso di errore…" => {
            "USB 正在格式化；如果发生错误，将列出已完成的阶段…"
        }
        "La guida è disponibile solo in italiano e francese." => "指南仅提供意大利语和法语版本。",
        "Ricerca dei dispositivi USB…" => "正在搜索 USB 设备…",
        "Nessun dispositivo USB idoneo trovato." => "未找到符合条件的 USB 设备。",
        "Dispositivi USB rilevati; verifica seriale e capacità prima di procedere." => {
            "已检测到 USB 设备；继续前请核对序列号和容量。"
        }
        "Salva o scarta le bozze prima di chiudere l'editor di configurazione." => {
            "关闭配置编辑器前请保存或放弃草稿。"
        }
        "Worker ancora attivo" => "工作线程仍在运行",
        "cartella utente non disponibile" => "用户文件夹不可用",
        "i" => "i",
        "Seduta in verifica" => "正在验证会话",
        "Le modifiche sono temporaneamente sospese; attendi il controllo degli artefatti." => {
            "正在检查生成文件，暂时无法修改；请稍候。"
        }
        "La seduta può contenere selezioni, build concluse e un’immagine USB non ancora copiata." => {
            "会话可能包含选择项、已完成的构建，以及尚未复制的 USB 映像。"
        }
        "Le bozze Configurazione devono essere salvate o scartate prima di uscire: il testo non salvato non viene incluso." => {
            "退出前必须保存或放弃配置草稿；未保存的文本不会包含在内。"
        }
        "Esci senza salvare" => "不保存并退出",
        "Verifica o salvataggio in corso; attendi il completamento." => {
            "正在验证或保存；请等待完成。"
        }
        "Riprendere la seduta salvata?" => "要恢复已保存的会话吗？",
        "Le scelte dei conflitti saranno riapplicate solo dopo una nuova ricognizione univoca. Una copia su USB non viene considerata verificata al ripristino." => {
            "只有在重新扫描并得到唯一结果后，才会重新应用冲突选择。恢复时不会将 USB 副本视为已验证。"
        }
        "Riprendi stato valido" => "恢复已验证状态",
        "Inizia senza riprendere" => "不恢复并开始",
        "Configurazione account" => "账户配置",
        "Sono presenti bozze non salvate: completale o scartale prima di chiudere l'editor." => {
            "存在未保存的草稿。请先完成或放弃草稿，再关闭编辑器。"
        }
        "Nota: la data importata può essere approssimata; controlla la nota e la fonte prima di escludere un punto." => {
            "注意：导入日期可能是近似值；排除项目之前，请检查备注和来源。"
        }
        "Seduta ripresa; una bozza non salvata richiede riapertura manuale." => {
            "会话已恢复；未保存的草稿需要手动重新打开。"
        }
        "Seduta ripresa; scelte conflitti osservazioni da ricontrollare." => {
            "会话已恢复；需要重新检查观察记录冲突选择。"
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::lookup;

    fn literal_arguments<'a>(source: &'a str, marker: &str) -> Vec<&'a str> {
        let mut arguments = Vec::new();
        let mut offset = 0;
        while let Some(relative) = source[offset..].find(marker) {
            let start = offset + relative + marker.len();
            let bytes = source.as_bytes();
            let mut end = start;
            let mut escaped = false;
            while end < bytes.len() {
                match (bytes[end], escaped) {
                    (b'\\', false) => escaped = true,
                    (b'"', false) => break,
                    (_, _) => escaped = false,
                }
                end += 1;
            }
            assert!(end < bytes.len(), "unterminated string after {marker}");
            arguments.push(&source[start..end]);
            offset = end + 1;
        }
        arguments
    }

    #[test]
    fn chinese_catalog_has_explicit_entries_and_no_fallback() {
        assert_eq!(lookup("Salva"), Some("保存"));
        assert_eq!(lookup("Lingua dell'interfaccia"), Some("界面语言"));
        assert_eq!(lookup("__UNKNOWN_SYNTHETIC_KEY__"), None);
    }

    #[test]
    fn chinese_catalog_covers_static_editor_inventory() {
        let source = include_str!("config_editor.rs");
        let production = source.split("#[cfg(test)]").next().unwrap_or(source);
        let missing = literal_arguments(production, "editor_i18n::text(\"")
            .into_iter()
            .chain(literal_arguments(production, "editor_i18n::interpolate(\""))
            .filter(|key| lookup(key).is_none())
            .collect::<Vec<_>>();
        assert!(
            missing.is_empty(),
            "Chinese catalog missing static editor text: {missing:?}"
        );
    }
}
