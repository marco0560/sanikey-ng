//! نصوص الواجهة العربية.

#[must_use]
pub(crate) fn lookup(italian: &str) -> Option<&'static str> {
    Some(match italian {
        "Salva e riprendi conserverà lo stato verificabile nella directory locale privata di SaniKey-ng." => {
            "سيحفظ خيار «حفظ واستئناف» الحالة القابلة للتحقق في المجلد المحلي الخاص بـ SaniKey-ng."
        }
        "Cartella log" => "مجلد السجل",
        "Aprire un profilo account per iniziare" => "افتح ملف حساب للبدء",
        "Lingua dell'interfaccia" => "لغة الواجهة",
        "Italiano" => "الإيطالية",
        "Français" => "الفرنسية",
        "English" => "الإنجليزية",
        "Deutsch" => "الألمانية",
        "Español" => "الإسبانية",
        "简体中文" => "الصينية المبسطة",
        "العربية" => "العربية",
        "Configurazione della GUI" => "إعدادات الواجهة",
        "Applica mostra in anteprima colori, caratteri e lingua senza salvarli. Salva impostazioni GUI conserva le modifiche." => {
            "يعرض «تطبيق» معاينة الألوان والخطوط واللغة المحددة دون حفظها. يحفظ «حفظ إعدادات الواجهة» التغييرات."
        }
        "Sfondo schermate" => "خلفية النوافذ",
        "Sfondo campi" => "خلفية الحقول",
        "Testo" => "النص",
        "Colore principale" => "اللون الأساسي",
        "Il contrasto fra testo e sfondo è basso: il testo potrebbe essere difficile da leggere." => {
            "التباين بين النص والخلفية منخفض، وقد يصعب قراءة النص."
        }
        "Il contrasto fra testo e sfondo dei campi è basso." => {
            "التباين بين النص وخلفية الحقول منخفض."
        }
        "Il colore principale ha poco contrasto con lo sfondo: titoli e collegamenti potrebbero essere poco leggibili." => {
            "تباين اللون الأساسي مع الخلفية منخفض، وقد يصعب قراءة العناوين والروابط."
        }
        "Il carattere selezionato non è leggibile. Scegline un altro o ripristina quello predefinito." => {
            "تعذرت قراءة الخط المحدد. اختر خطاً آخر أو استعد الخط الافتراضي."
        }
        "Dimensione carattere interfaccia" => "حجم خط الواجهة",
        "Dimensione carattere editor" => "حجم خط المحرر",
        "Carattere interfaccia" => "خط الواجهة",
        "Predefinito" => "افتراضي",
        "Editor iniziale" => "المحرر الافتراضي",
        "Guidato" => "موجّه",
        "TOML avanzato" => "TOML متقدم",
        "Esterno" => "خارجي",
        "Programma editor esterno (senza argomenti)" => "برنامج المحرر الخارجي (من دون معاملات)",
        "Scegli programma…" => "اختر برنامجاً…",
        "Programmi installati" => "البرامج المثبتة",
        "Scegli un programma" => "اختر برنامجاً",
        "Indica il programma per usare l'editor esterno." => "حدد البرنامج لاستخدام المحرر الخارجي.",
        "Impostazioni salvate" => "تم حفظ الإعدادات",
        "Modifiche non salvate" => "تغييرات غير محفوظة",
        "Applica" => "تطبيق",
        "Informazioni" => "حول التطبيق",
        "Preferenze" => "التفضيلات",
        " alla riga {line}" => " في السطر {line}",
        " alla riga {line}, colonna {column}" => " في السطر {line}، العمود {column}",
        "Abilitato" => "مفعّل",
        "Aggiungi" => "إضافة",
        "Aggiungi elemento" => "إضافة عنصر",
        "Aggiungi file" => "إضافة ملف",
        "Aggiungi record vuoto" => "إضافة سجل فارغ",
        "Aggiungi voce" => "إضافة إدخال",
        "Aiuto per {full_path}" => "مساعدة حول {full_path}",
        "Apri editor esterno" => "فتح المحرر الخارجي",
        "Apri editor esterno (predefinito)" => "فتح المحرر الخارجي (الافتراضي)",
        "Apri l'aiuto per questo campo" => "فتح المساعدة لهذا الحقل",
        "Attenzione" => "تنبيه",
        "Cerca" => "بحث",
        "Chiudere la sessione rimuove il file temporaneo e non termina il processo." => {
            "يؤدي إغلاق الجلسة إلى حذف الملف المؤقت، ولا ينهي العملية."
        }
        "Chiudi" => "إغلاق",
        "Chiudi senza aggiornare il log" => "إغلاق دون تحديث السجل",
        "Chiudi sessione editor" => "إغلاق جلسة المحرر",
        "Codice di uscita dell'editor: {code}." => "رمز خروج المحرر: {code}.",
        "Completa o correggi i campi numerici e data/ora incompleti. Puoi usare «Scarta modifiche in memoria» per eliminarli." => {
            "أكمل الحقول الرقمية وحقول التاريخ/الوقت أو صححها. يمكنك استخدام «تجاهل التغييرات في الذاكرة» لحذفها."
        }
        "Completa o scarta i campi guidati incompleti prima di aprire l'editor esterno." => {
            "أكمل الحقول الموجّهة غير المكتملة أو تجاهلها قبل فتح المحرر الخارجي."
        }
        "Completa tutte le build selezionate prima di preparare un'immagine USB." => {
            "أكمل عمليات الإنشاء المحددة قبل تجهيز صورة USB."
        }
        "Completa un preflight prima della build." => "أكمل الفحص الأولي قبل الإنشاء.",
        "Completa un preflight prima della revisione AIFA." => "أكمل الفحص الأولي قبل مراجعة AIFA.",
        "Completa un preflight prima di importare le osservazioni." => {
            "أكمل الفحص الأولي قبل استيراد الملاحظات."
        }
        "Conferma" => "تأكيد",
        "Conferma eliminazione file" => "تأكيد حذف الملف",
        "Configurazione applicata. Ricaricare il profilo prima di continuare." => {
            "طُبقت الإعدادات. أعد تحميل الملف الشخصي قبل المتابعة."
        }
        "Conflitti rilevati: {conflicts}" => "التعارضات المكتشفة: {conflicts}",
        "Contenuto TOML avanzato" => "محتوى TOML متقدم",
        "Controllo preliminare valido; la verifica completa viene eseguita all'applicazione." => {
            "الفحص الأولي صالح؛ يُجرى التحقق الكامل عند التطبيق."
        }
        "Copia" => "نسخ",
        "Crea cartella metadata privata" => "إنشاء مجلد بيانات وصفية خاص",
        "Crea dizionario vuoto" => "إنشاء قاموس فارغ",
        "Crea file vuoto selezionato" => "إنشاء الملف المحدد فارغاً",
        "Creazione dizionario fallita: {error}" => "فشل إنشاء القاموس: {error}",
        "Data download" => "تاريخ التنزيل",
        "Data e ora" => "التاريخ والوقت",
        "Data/ora" => "التاريخ/الوقت",
        "Destinazione build" => "وجهة الإنشاء",
        "Disabilitato" => "معطّل",
        "Dispositivi USB rilevati; verifica seriale e capacità prima di procedere." => {
            "تم اكتشاف أجهزة USB؛ تحقق من الرقم التسلسلي والسعة قبل المتابعة."
        }
        "Dizionario creato: {path}. Collega questo percorso nel file Account e applica il profilo." => {
            "أُنشئ القاموس: {path}. اربط هذا المسار في ملف الحساب ثم طبّق الملف الشخصي."
        }
        "Documenti" => "المستندات",
        "Editor esterno" => "محرر خارجي",
        "Editor guidato" => "محرر موجّه",
        "Editor guidato non disponibile con sintassi non valida." => {
            "المحرر الموجّه غير متاح عند وجود صياغة غير صالحة."
        }
        "Elenco" => "قائمة",
        "Elimina file selezionato…" => "حذف الملف المحدد…",
        "Elimina il file selezionato" => "حذف الملف المحدد",
        "Errore" => "خطأ",
        "Esiste già una sessione di editor esterno per questo documento." => {
            "توجد بالفعل جلسة محرر خارجي لهذا المستند."
        }
        "FI locale" => "FI محلي",
        "Farmaci" => "الأدوية",
        "File condivisi o misti" => "ملفات مشتركة أو مختلطة",
        "File della persona" => "ملف الشخص",
        "File della sessione" => "ملف الجلسة",
        "File generato: una successiva importazione può sovrascrivere le modifiche." => {
            "ملف مولّد: قد تستبدل عملية استيراد لاحقة التعديلات."
        }
        "File globali" => "ملفات عامة",
        "File selezionato: {name}" => "الملف المحدد: {name}",
        "Filesystem: {} · UUID: {} · liberi: {} byte" => {
            "نظام الملفات: {} · UUID: {} · المساحة المتاحة: {} بايت"
        }
        "Forma" => "الشكل",
        "Formattazione completata e verificata: GPT, una partizione exFAT. Fasi: {phases}." => {
            "اكتملت التهيئة والتحقق: GPT وقسم exFAT واحد. المراحل: {phases}."
        }
        "Guida completa" => "الدليل الكامل",
        "Il campo {path} è cambiato mentre era incompleto. Apri di nuovo la sezione e salva la bozza." => {
            "تغيّر الحقل {path} أثناء عدم اكتماله. افتح القسم مجدداً واحفظ المسودة."
        }
        "Il file attivo è cambiato dall'apertura. La bozza resta invariata. Ricaricare la base mantiene la bozza senza unione automatica; applicandola, sostituirà le modifiche esterne." => {
            "تغيّر الملف النشط منذ فتحه. تبقى المسودة كما هي. تؤدي إعادة تحميل الأساس إلى الاحتفاظ بالمسودة دون دمج تلقائي؛ وسيؤدي تطبيقها إلى استبدال التغييرات الخارجية."
        }
        "Il file selezionato sarà eliminato definitivamente. Verifica ambito e percorso prima di confermare." => {
            "سيُحذف الملف المحدد نهائياً. تحقق من النطاق والمسار قبل التأكيد."
        }
        "Il nome del dizionario deve iniziare con dizionario- e terminare con .toml." => {
            "يجب أن يبدأ اسم القاموس بـ dizionario- وينتهي بـ .toml."
        }
        "Il percorso metadata esiste ma non è una cartella." => {
            "مسار البيانات الوصفية موجود لكنه ليس مجلداً."
        }
        "Il profilo non configura un dizionario di ricerca: la ricerca usa le espansioni predefinite." => {
            "لا يضبط الملف الشخصي قاموس بحث؛ يستخدم البحث التوسعات الافتراضية."
        }
        "Importa modifiche dall'editor" => "استيراد التغييرات من المحرر",
        "Importa/aggiorna osservazioni" => "استيراد/تحديث الملاحظات",
        "Impossibile controllare il percorso metadata." => "تعذر فحص مسار البيانات الوصفية.",
        "Inserire un numero decimale valido per {path}, oppure salvare la bozza privata per continuare la correzione in TOML avanzato." => {
            "أدخل رقماً عشرياً صالحاً لـ {path}، أو احفظ المسودة الخاصة لمتابعة التصحيح في TOML المتقدم."
        }
        "Inserire un numero intero valido per {path}, oppure salvare la bozza privata per continuare la correzione in TOML avanzato." => {
            "أدخل عدداً صحيحاً صالحاً لـ {path}، أو احفظ المسودة الخاصة لمتابعة التصحيح في TOML المتقدم."
        }
        "Inserire una chiave non vuota." => "أدخل مفتاحاً غير فارغ.",
        "Inserire una data/ora TOML valida per {path}, oppure salvare la bozza privata per continuare la correzione in TOML avanzato." => {
            "أدخل تاريخاً/وقتاً صالحاً بصيغة TOML لـ {path}، أو احفظ المسودة الخاصة لمتابعة التصحيح في TOML المتقدم."
        }
        "Intero" => "عدد صحيح",
        "Intestazione TOML non valida." => "ترويسة TOML غير صالحة.",
        "La base account o il dizionario è stata ricaricata. Ricarica il profilo e il contesto prima di applicare file dipendenti." => {
            "أُعيد تحميل أساس الحساب أو القاموس. أعد تحميل الملف الشخصي والسياق قبل تطبيق الملفات التابعة."
        }
        "La bozza contiene campi guidati incompleti; importazione rifiutata." => {
            "تحتوي المسودة على حقول موجّهة غير مكتملة؛ رُفض الاستيراد."
        }
        "La bozza interna è cambiata dall'apertura dell'editor esterno. Chiudi la sessione e riaprila dalla bozza corrente." => {
            "تغيّرت المسودة الداخلية منذ فتح المحرر الخارجي. أغلق الجلسة وأعد فتحها من المسودة الحالية."
        }
        "La cartella metadata è un collegamento simbolico; creazione rifiutata." => {
            "مجلد البيانات الوصفية رابط رمزي؛ رُفض الإنشاء."
        }
        "La chiave esiste già in questa sezione." => "المفتاح موجود بالفعل في هذا القسم.",
        "La guida è disponibile solo in italiano e francese." => {
            "الدليل متاح بالإيطالية والفرنسية فقط."
        }
        "La posizione del valore TOML non è sicura per una modifica." => {
            "موضع قيمة TOML غير آمن للتعديل."
        }
        "Le modifiche ai file attivi sono disabilitate mentre un'operazione è in corso." => {
            "تعديل الملفات النشطة معطل أثناء تنفيذ عملية."
        }
        "Le modifiche si sovrappongono o non corrispondono più al testo corrente." => {
            "التعديلات متداخلة أو لم تعد تطابق النص الحالي."
        }
        "Metadati · {label}" => "البيانات الوصفية · {label}",
        "Modifica del file" => "تعديل الملف",
        "Modifica i valori e le voci mantenendo invariati i byte delle altre sezioni." => {
            "عدّل القيم والإدخالات مع إبقاء بايتات الأقسام الأخرى دون تغيير."
        }
        "Modifica la bozza privata nell'editor esterno, salvala e poi importa esplicitamente le modifiche." => {
            "عدّل المسودة الخاصة في المحرر الخارجي واحفظها، ثم استورد التغييرات صراحةً."
        }
        "Nessun dispositivo USB idoneo trovato." => "لم يُعثر على جهاز USB مناسب.",
        "Nessun documento di configurazione modificabile è stato trovato." => {
            "لم يُعثر على مستند إعداد قابل للتعديل."
        }
        "Nessun documento disponibile." => "لا يوجد مستند متاح.",
        "Nessuna bozza salvata da ripristinare o scartare." => {
            "لا توجد مسودة محفوظة لاستعادتها أو تجاهلها."
        }
        "Nessuna misurazione disponibile." => "لا يوجد قياس متاح.",
        "Nome del dizionario non valido." => "اسم القاموس غير صالح.",
        "Numero" => "رقم",
        "Numero decimale" => "عدد عشري",
        "Nuova chiave" => "مفتاح جديد",
        "Nuovo campo" => "حقل جديد",
        "Nuovo dizionario nella cartella metadata" => "قاموس جديد في مجلد البيانات الوصفية",
        "Nuovo file punti osservazioni" => "ملف جديد لنقاط الملاحظات",
        "Percorso TOML" => "مسار TOML",
        "Percorso immagine:" => "مسار الصورة:",
        "Percorso: {path}" => "المسار: {path}",
        "Posizione TOML non disponibile per {path}." => "موضع TOML غير متاح لـ {path}.",
        "Posizione array TOML non valida." => "موضع مصفوفة TOML غير صالح.",
        "Posizione della sezione TOML non disponibile." => "موضع قسم TOML غير متاح.",
        "Preflight" => "الفحص الأولي",
        "Punti osservazioni · {name}" => "نقاط الملاحظات · {name}",
        "Questa è una sezione implicita creata da chiavi puntate; aggiungere la voce dall'editor TOML avanzato per evitare di cambiare ambito." => {
            "هذا قسم ضمني أنشأته مفاتيح متداخلة؛ أضف الإدخال من محرر TOML المتقدم لتجنب تغيير النطاق."
        }
        "RCP locale" => "RCP محلي",
        "Ricarica base mantenendo la bozza" => "إعادة تحميل الأساس مع الاحتفاظ بالمسودة",
        "Ricaricare il profilo dal file aggiornato prima di riaprire i documenti dipendenti." => {
            "أعد تحميل الملف الشخصي من الملف المحدّث قبل فتح المستندات التابعة."
        }
        "Rimuovi campo" => "إزالة الحقل",
        "Rimuovi elemento" => "إزالة العنصر",
        "Rimuovi record" => "إزالة السجل",
        "Rimuovi sezione" => "إزالة القسم",
        "Rimuovi voce" => "إزالة الإدخال",
        "Ripristina bozza" => "استعادة المسودة",
        "Salva bozza privata" => "حفظ المسودة الخاصة",
        "Salva la bozza corrente oppure scarta le modifiche in memoria prima di ripristinare quella salvata." => {
            "احفظ المسودة الحالية أو تجاهل التغييرات في الذاكرة قبل استعادة المسودة المحفوظة."
        }
        "Salva la bozza o scarta le modifiche prima di scegliere un altro file." => {
            "احفظ المسودة أو تجاهل التغييرات قبل اختيار ملف آخر."
        }
        "Salva o scarta le bozze degli altri documenti prima di applicare e ricaricare il profilo." => {
            "احفظ مسودات المستندات الأخرى أو تجاهلها قبل تطبيق الملف الشخصي وإعادة تحميله."
        }
        "Salva tutte le bozze modificate" => "حفظ كل المسودات المعدلة",
        "Salvare o scartare tutte le bozze modificate prima di cambiare il profilo selezionato." => {
            "احفظ كل المسودات المعدلة أو تجاهلها قبل تغيير الملف الشخصي المحدد."
        }
        "SaniKey" => "SaniKey-ng",
        "Scarta bozza salvata" => "تجاهل المسودة المحفوظة",
        "Scarta modifiche in memoria" => "تجاهل التغييرات في الذاكرة",
        "Scegliere sì o no." => "اختر نعم أو لا.",
        "Scelta del file" => "اختيار الملف",
        "Seleziona almeno una persona prima di importare." => {
            "حدد شخصاً واحداً على الأقل قبل الاستيراد."
        }
        "Sezione {path}" => "القسم {path}",
        "Sintassi TOML non valida{location}. L'editor guidato è disattivato finché la bozza non è corretta." => {
            "صياغة TOML غير صالحة{location}. يظل المحرر الموجّه معطلاً حتى تصحيح المسودة."
        }
        "Sintassi e validazione semantica valide." => "الصياغة والتحقق الدلالي صالحان.",
        "Sì/No" => "نعم/لا",
        "Tabella" => "جدول",
        "Tipo" => "النوع",
        "Un altro file da cui dipendono queste regole è cambiato. Aprilo e ricarica la base mantenendo la bozza prima di applicare." => {
            "تغيّر ملف آخر تعتمد عليه هذه القواعد. افتحه وأعد تحميل الأساس مع الاحتفاظ بالمسودة قبل التطبيق."
        }
        "Un file di contesto non è più verificabile. Riaprire il profilo prima di applicare." => {
            "تعذر التحقق من أحد ملفات السياق. أعد فتح الملف الشخصي قبل التطبيق."
        }
        "Usa un nome .toml con lettere, numeri, trattini o underscore." => {
            "استخدم اسماً بامتداد .toml يحتوي أحرفاً أو أرقاماً أو شرطات أو شرطات سفلية."
        }
        "Validazione semantica: {message}" => "التحقق الدلالي: {message}",
        "Valore" => "قيمة",
        "Verrà creata una struttura vuota da compilare qui sotto." => {
            "سيُنشأ هيكل فارغ لتعبئته أدناه."
        }
        "assente" => "غير موجود",
        "disponibile" => "متاح",
        "nessun documento locale" => "لا يوجد مستند محلي",
        "nome" => "الاسم",
        "non indicata" => "غير محددة",
        "non indicato" => "غير محدد",
        "non registrata" => "غير مسجلة",
        "Annulla" => "إلغاء",
        "Annulla dopo la persona corrente" => "الإلغاء بعد معالجة الشخص الحالي",
        "Annullamento richiesto; attendo il punto sicuro." => "طُلب الإلغاء؛ جارٍ انتظار نقطة آمنة.",
        "Apri la guida completa" => "فتح الدليل الكامل",
        "Apri profilo… (Ctrl+O)" => "فتح ملف شخصي… (Ctrl+O)",
        "Apri un profilo prima di salvare la seduta." => "افتح ملفاً شخصياً قبل حفظ الجلسة.",
        "Attendi la conclusione dell’operazione attiva prima di salvare la seduta." => {
            "انتظر انتهاء العملية الجارية قبل حفظ الجلسة."
        }
        "Attendi la fine dell'operazione in corso per continuare con USB." => {
            "انتظر انتهاء العملية الجارية للمتابعة مع USB."
        }
        "Attendi la fine dell'operazione in corso." => "انتظر انتهاء العملية الجارية.",
        "Attendo la fine dell'operazione prima di iniziare una nuova sessione." => {
            "بانتظار انتهاء العملية قبل بدء جلسة جديدة."
        }
        "Avvia build incrementale" => "بدء الإنشاء التزايدي",
        "Avvia una nuova registrazione" => "بدء تسجيل جديد",
        "Build annullata al punto sicuro." => "أُلغي الإنشاء عند نقطة آمنة.",
        "Build completata." => "اكتمل الإنشاء.",
        "Build in corso; l'annullamento viene applicato al termine della persona corrente." => {
            "الإنشاء جارٍ؛ سيُنفذ الإلغاء بعد معالجة الشخص الحالي."
        }
        "Carica un profilo per scegliere le cartelle e avviare i flussi." => {
            "حمّل ملفاً شخصياً لاختيار المجلدات وبدء العمليات."
        }
        "Caricamento dei farmaci e dei riferimenti AIFA…" => "جارٍ تحميل الأدوية ومراجع AIFA…",
        "Cerca nome e principio attivo" => "البحث بالاسم والمادة الفعالة",
        "Cerca testo" => "البحث عن نص",
        "Chiusura autorizzata senza aggiornamento completo del log." => {
            "تم السماح بالإغلاق دون إكمال تحديث السجل."
        }
        "Chiusura forzata; l'operazione attiva potrebbe non aver completato i propri artefatti." => {
            "إغلاق قسري؛ قد لا تكون العملية الجارية قد أكملت ملفاتها الناتجة."
        }
        "Chiusura in attesa: annullamento richiesto al worker; attendo il completamento." => {
            "الإغلاق معلّق: طُلب الإلغاء من العامل؛ بانتظار انتهائه."
        }
        "Completa le build selezionate prima di preparare un'immagine USB." => {
            "أكمل عمليات الإنشاء المحددة قبل تجهيز صورة USB."
        }
        "Completa questo controllo prima di avviare AIFA o Build." => {
            "أكمل هذا الفحص قبل بدء AIFA أو الإنشاء."
        }
        "Completa tutte le build selezionate prima di preparare l'immagine USB." => {
            "أكمل عمليات الإنشاء المحددة قبل تجهيز صورة USB."
        }
        "Completa tutti i percorsi delle persone selezionate prima del preflight." => {
            "أكمل مسارات الأشخاص المحددين قبل الفحص الأولي."
        }
        "Con rsync-preferred si usa rsync se disponibile e la verifica riesce; altrimenti si usa il metodo portabile." => {
            "تستخدم rsync-preferred برنامج rsync عند توفره ونجاح التحقق؛ وإلا فتُستخدم الطريقة المحمولة."
        }
        "Conferma candidato e verifica FI/RCP" => "تأكيد المرشح والتحقق من FI/RCP",
        "Conferma esplicitamente la destinazione prima della copia." => {
            "أكد الوجهة صراحةً قبل النسخ."
        }
        "Conferma il volume selezionato prima di avviare la copia." => {
            "أكد وحدة التخزين المحددة قبل بدء النسخ."
        }
        "Conferma l'avviso e digita l'identificatore completo del dispositivo." => {
            "أكد التحذير واكتب المعرّف الكامل للجهاز."
        }
        "Conferma nuova sessione" => "تأكيد جلسة جديدة",
        "Conferma stato non AIFA" => "تأكيد الحالة غير المرتبطة بـ AIFA",
        "Confermo che il volume mostrato è quello corretto e autorizzo l'aggiornamento dei file SaniKey nella sua radice." => {
            "أؤكد أن وحدة التخزين المعروضة صحيحة وأسمح بتحديث ملفات SaniKey في جذرها."
        }
        "Confermo di voler registrare contenuti privati per questa sessione." => {
            "أؤكد رغبتي في تسجيل محتوى خاص لهذه الجلسة."
        }
        "Confermo l'avvio di una nuova registrazione e la creazione di un nuovo file." => {
            "أؤكد بدء تسجيل جديد وإنشاء ملف جديد."
        }
        "Confronta i dati locali con quelli del candidato AIFA; verifica le differenze prima di confermare." => {
            "قارن البيانات المحلية ببيانات مرشح AIFA وتحقق من الاختلافات قبل التأكيد."
        }
        "Continua ad attendere" => "متابعة الانتظار",
        "Controlla preflight e anomalie" => "مراجعة الفحص الأولي والحالات غير الطبيعية",
        "Controllo dei conflitti tra osservazioni…" => "جارٍ فحص التعارضات بين الملاحظات…",
        "Controllo privacy, metadati, documenti e duplicati…" => {
            "جارٍ فحص الخصوصية والبيانات الوصفية والمستندات والتكرارات…"
        }
        "Copia USB in corso; verifica finale in attesa…" => {
            "جارٍ نسخ USB؛ التحقق النهائي قيد الانتظار…"
        }
        "Copia annullata; il target può essere parziale e può essere riallineato ripetendo la copia." => {
            "أُلغي النسخ؛ قد تكون الوجهة جزئية ويمكن مزامنتها بإعادة النسخ."
        }
        "Copia completata e immagine USB validata sul volume." => {
            "اكتمل النسخ والتحقق من صورة USB على وحدة التخزين."
        }
        "Copia, verifica e mostra il risultato" => "نسخ والتحقق وعرض النتيجة",
        "Dati locali del medicinale" => "البيانات المحلية للدواء",
        "Disattiva" => "تعطيل",
        "Durante la build, non modificare il profilo, i documenti o i file di configurazione e sfondo; le modifiche rilevate fanno scartare il risultato." => {
            "أثناء الإنشاء، لا تعدّل الملف الشخصي أو المستندات أو ملفات الإعداد والخلفية؛ فالتغييرات المكتشفة تؤدي إلى تجاهل النتيجة."
        }
        "Durante la copia, nessun altro processo deve modificare il volume." => {
            "يجب ألا تعدّل أي عملية أخرى وحدة التخزين أثناء النسخ."
        }
        "Esci da SaniKey" => "الخروج من SaniKey-ng",
        "Escludi il punto {id}" => "استبعاد النقطة {id}",
        "Evento terminale inatteso." => "حدث ختامي غير متوقع.",
        "Export USB Linux" => "تصدير USB لنظام Linux",
        "File TOML degli account. I percorsi relativi sono risolti rispetto alla base del profilo." => {
            "ملف TOML للحسابات. تُحل المسارات النسبية انطلاقاً من جذر الملف الشخصي."
        }
        "File temporaneo della sessione, visualizzato in sola lettura." => {
            "ملف مؤقت للجلسة معروض للقراءة فقط."
        }
        "Formattazione USB in corso; le fasi completate saranno indicate in caso di errore…" => {
            "جارٍ تهيئة USB؛ ستُذكر المراحل المكتملة عند حدوث خطأ…"
        }
        "Guida all'uso" => "دليل الاستخدام",
        "I percorsi o la selezione della sessione sono cambiati. Salva o scarta le bozze prima di aggiornare il contesto." => {
            "تغيّرت المسارات أو اختيارات الجلسة. احفظ المسودات أو تجاهلها قبل تحديث السياق."
        }
        "I percorsi relativi digitati sono risolti rispetto alla base del profilo." => {
            "تُحل المسارات النسبية المُدخلة انطلاقاً من جذر الملف الشخصي."
        }
        "I punti selezionati saranno esclusi dalle serie di osservazioni della build. Le versioni originali restano immutate; la stessa misura può comparire in altri punti derivati, nei documenti originali e nei report di estrazione." => {
            "ستُستبعد النقاط المحددة من سلاسل الملاحظات في الإنشاء. تبقى النسخ الأصلية دون تغيير؛ وقد تظهر القياسات نفسها في نقاط مشتقة أخرى أو المستندات الأصلية أو تقارير الاستخراج."
        }
        "Il preflight è già disponibile qui sotto; modifica la selezione o ripetilo." => {
            "الفحص الأولي متاح أدناه؛ عدّل الاختيار أو أعد الفحص."
        }
        "Il profilo o il dizionario sono cambiati esternamente. Salva le bozze e ricarica il contesto prima di applicare altre modifiche." => {
            "تغيّر الملف الشخصي أو القاموس من الخارج. احفظ المسودات وأعد تحميل السياق قبل تطبيق تغييرات أخرى."
        }
        "Il salvataggio della seduta non supera la verifica; risultati e selezioni non sono stati ripristinati." => {
            "لم يجتز حفظ الجلسة التحقق؛ لم تُستعد النتائج والاختيارات."
        }
        "Il worker del salvataggio si è interrotto; nessuno stato è stato dichiarato salvato." => {
            "توقف عامل الحفظ؛ لم يُعلن حفظ أي حالة."
        }
        "Importa o aggiorna le osservazioni prima della build; i metadati curati restano invariati." => {
            "استورد الملاحظات أو حدّثها قبل الإنشاء؛ تبقى البيانات الوصفية المنقحة دون تغيير."
        }
        "Importa/aggiorna osservazioni e rileva conflitti" => {
            "استيراد/تحديث الملاحظات واكتشاف التعارضات"
        }
        "Importazione delle osservazioni e rilevamento dei conflitti…" => {
            "جارٍ استيراد الملاحظات واكتشاف التعارضات…"
        }
        "Includi questa persona" => "تضمين هذا الشخص",
        "Inserisci il testo per la ricerca manuale." => "أدخل نصاً للبحث اليدوي.",
        "Inserisci un testo per la ricerca manuale AIFA." => "أدخل نصاً للبحث اليدوي في AIFA.",
        "L'importazione delle osservazioni è riuscita; la successiva build ha rilevato un errore distinto. Consulta i dettagli nella scheda Build." => {
            "نجح استيراد الملاحظات؛ لكن الإنشاء اللاحق كشف خطأً منفصلاً. راجع التفاصيل في تبويب الإنشاء."
        }
        "La copia sostituisce i file SaniKey nella radice del volume e rimuove gli artefatti SaniKey obsoleti. Gli altri file del volume restano intatti." => {
            "يستبدل النسخ ملفات SaniKey في جذر وحدة التخزين ويحذف الملفات الناتجة القديمة الخاصة بـ SaniKey. تبقى الملفات الأخرى كما هي."
        }
        "La preparazione e la copia USB del desktop sono disponibili su Linux." => {
            "تجهيز USB ونسخه من الواجهة متاحان على Linux."
        }
        "La strategia di copia USB configurata non è valida." => {
            "استراتيجية نسخ USB المضبوطة غير صالحة."
        }
        "Le ricerche online vengono eseguite fuori dalla finestra. Il riferimento si salva solo dopo conferma e verifica di FI e RCP." => {
            "تُجرى عمليات البحث عبر الإنترنت خارج النافذة. لا يُحفظ المرجع إلا بعد تأكيد FI وRCP والتحقق منهما."
        }
        "Le scelte di questa schermata non modificano il file del profilo." => {
            "لا تغيّر اختيارات هذه الشاشة ملف الملف الشخصي."
        }
        "Le scelte e i risultati della sessione saranno azzerati. I file salvati non saranno cancellati; eventuali bozze non salvate andranno perse." => {
            "ستُصفّر اختيارات الجلسة ونتائجها. لن تُحذف الملفات المحفوظة، لكن ستُفقد المسودات غير المحفوظة."
        }
        "Lettura del filesystem e dello spazio libero del volume…" => {
            "جارٍ قراءة نظام الملفات والمساحة المتاحة في وحدة التخزين…"
        }
        "Licenza del carattere incorporato" => "ترخيص الخط المضمّن",
        "Licenza del programma" => "ترخيص البرنامج",
        "Modifica selezione" => "تعديل الاختيار",
        "Nessun candidato da confermare." => "لا يوجد مرشح لتأكيده.",
        "Nessun duplicato rilevato." => "لم يُكتشف أي تكرار.",
        "Nessuna persona selezionata: selezionane almeno una." => {
            "لم يُحدد أي شخص؛ حدد شخصاً واحداً على الأقل."
        }
        "Operazione interrotta senza esito; controlla gli artefatti e ripeti la build incrementale." => {
            "انقطعت العملية دون نتيجة؛ افحص الملفات الناتجة وأعد الإنشاء التزايدي."
        }
        "Per avviare il preflight, carica prima un profilo nella scheda Profilo." => {
            "لبدء الفحص الأولي، حمّل ملفاً شخصياً في تبويب الملف الشخصي أولاً."
        }
        "Per creare o modificare il file dei profili usa la scheda Configurazione." => {
            "لإنشاء ملف التعريف أو تعديله، استخدم تبويب الإعدادات."
        }
        "Persona per dizionari e regole" => "الشخص الخاص بالقواميس والقواعد",
        "Preflight obbligatorio" => "الفحص الأولي مطلوب",
        "Prepara e valida immagine USB" => "تجهيز صورة USB والتحقق منها",
        "Preparazione e validazione dell'immagine USB multi-persona…" => {
            "جارٍ تجهيز صورة USB متعددة الأشخاص والتحقق منها…"
        }
        "Profilo account" => "ملف الحساب",
        "Profilo non caricato." => "لم يتم تحميل ملف شخصي.",
        "Punti esclusi dalle serie di osservazioni: {count}. La stessa misura può comparire in altri punti derivati, nei documenti originali e nei report di estrazione." => {
            "النقاط المستبعدة من سلاسل الملاحظات: {count}. قد يظهر القياس نفسه في نقاط مشتقة أخرى أو المستندات الأصلية أو تقارير الاستخراج."
        }
        "Può includere dati privati. La copertura delle funzioni è progressiva e il log può avere omissioni." => {
            "قد يتضمن بيانات خاصة. تغطية الوظائف تدريجية وقد يحتوي السجل على فجوات."
        }
        "Può registrare dati sanitari, percorsi e altro testo privato mostrato nella GUI." => {
            "قد يسجل بيانات صحية ومسارات ونصوصاً خاصة أخرى تظهر في الواجهة."
        }
        "Registra eventi operativi senza testo privato della GUI." => {
            "يسجل أحداث التشغيل دون النصوص الخاصة من الواجهة."
        }
        "Registrazione" => "التسجيل",
        "Registrazione interrotta o incompleta; verifica il file di log." => {
            "التسجيل منقطع أو غير مكتمل؛ تحقق من ملف السجل."
        }
        "Registrazione log per questa sessione" => "تسجيل سجل هذه الجلسة",
        "Ricarica il profilo prima di avviare la build." => {
            "أعد تحميل الملف الشخصي قبل بدء الإنشاء."
        }
        "Ricarica profilo e contesto" => "إعادة تحميل الملف الشخصي والسياق",
        "Ricerca dei dispositivi USB…" => "جارٍ البحث عن أجهزة USB…",
        "Ricerca manuale" => "بحث يدوي",
        "Riepilogo preflight" => "ملخص الفحص الأولي",
        "Rifai preflight" => "إعادة الفحص الأولي",
        "Riferimenti farmaceutici AIFA" => "مراجع الأدوية من AIFA",
        "Risultato importazione osservazioni" => "نتيجة استيراد الملاحظات",
        "Rivedi i documenti duplicati" => "مراجعة المستندات المكررة",
        "Rivedi riferimenti AIFA" => "مراجعة مراجع AIFA",
        "Salva le altre bozze prima di ricaricare il profilo." => {
            "احفظ المسودات الأخرى قبل إعادة تحميل الملف الشخصي."
        }
        "Salva le bozze modificate nella scheda Configurazione prima di cambiare profilo." => {
            "احفظ المسودات المعدلة في تبويب الإعدادات قبل تغيير الملف الشخصي."
        }
        "Salva o scarta le bozze modificate nella scheda Configurazione prima di chiudere." => {
            "احفظ المسودات المعدلة أو تجاهلها في تبويب الإعدادات قبل الإغلاق."
        }
        "Salva o scarta le bozze nella scheda Configurazione prima di salvare la seduta; il testo non salvato non viene incluso." => {
            "احفظ المسودات أو تجاهلها في تبويب الإعدادات قبل حفظ الجلسة؛ لن يُضمّن النص غير المحفوظ."
        }
        "Salva o scarta le bozze prima di chiudere l'editor di configurazione." => {
            "احفظ المسودات أو تجاهلها قبل إغلاق محرر الإعدادات."
        }
        "Salva seduta e chiudi" => "حفظ الجلسة والخروج",
        "Salvataggio privato della seduta in corso…" => "جارٍ حفظ الجلسة بشكل خاص…",
        "Scegli e conferma un volume Linux per poter copiare l'immagine." => {
            "اختر وحدة تخزين Linux وأكدها لنسخ الصورة."
        }
        "Scegli un file account nella scheda Profilo per iniziare a modificare la configurazione." => {
            "اختر ملف حساب في تبويب الملف الشخصي لبدء تعديل الإعدادات."
        }
        "Scegli volume Linux…" => "اختر وحدة تخزين Linux…",
        "Scegli…" => "اختيار…",
        "Se FI o RCP non sono disponibili, riprova più tardi confermando nuovamente il candidato." => {
            "إذا لم يتوفر FI أو RCP، أعد المحاولة لاحقاً بتأكيد المرشح مجدداً."
        }
        "Seduta salvata in modo privato; puoi riprenderla al prossimo avvio." => {
            "حُفظت الجلسة بشكل خاص؛ يمكنك استئنافها عند التشغيل التالي."
        }
        "Seleziona almeno una persona per avviare il preflight." => {
            "حدد شخصاً واحداً على الأقل لبدء الفحص الأولي."
        }
        "Seleziona almeno una persona prima di avviare la build." => {
            "حدد شخصاً واحداً على الأقل قبل بدء الإنشاء."
        }
        "Seleziona almeno una persona prima di importare le osservazioni." => {
            "حدد شخصاً واحداً على الأقل قبل استيراد الملاحظات."
        }
        "Seleziona almeno una persona prima di rivedere i farmaci AIFA." => {
            "حدد شخصاً واحداً على الأقل قبل مراجعة أدوية AIFA."
        }
        "Stato registrato: non applicabile ad AIFA." => "الحالة المسجلة: لا ينطبق على AIFA.",
        "Stato: attiva" => "الحالة: نشطة",
        "Stato: non attiva" => "الحالة: غير نشطة",
        "Strategia di copia USB" => "استراتيجية نسخ USB",
        "Su Windows la ripresa della seduta è disabilitata perché le ACL della directory di stato non sono verificate da SaniKey." => {
            "استئناف الجلسة معطل على Windows لأن SaniKey لا يتحقق من قوائم ACL لمجلد الحالة."
        }
        "Su sistemi non Unix l'accesso ai log dipende dalle ACL ereditate, non verificate dalla GUI." => {
            "في الأنظمة غير Unix، يعتمد الوصول إلى السجلات على قوائم ACL الموروثة التي لا تتحقق منها الواجهة."
        }
        "Traccia" => "السجل",
        "Verifica del salvataggio della seduta in corso…" => "جارٍ التحقق من حفظ الجلسة…",
        "Visualizza riepilogo in sola lettura" => "عرض الملخص للقراءة فقط",
        "Worker ancora attivo" => "العامل ما زال نشطاً",
        "cartella utente non disponibile" => "مجلد المستخدم غير متاح",
        "i" => "م",
        "Salva" => "حفظ",
        "Tutti" => "جميع الأشخاص",
        "Scegli una persona e un file. Per i file comuni a più persone, scegli Tutti." => {
            "اختر شخصاً وملفاً. للملفات المشتركة بين عدة أشخاص، اختر «جميع الأشخاص»."
        }
        "Seleziona una persona" => "اختر شخصاً",
        "Persona" => "الشخص",
        "Seleziona un file" => "اختر ملفاً",
        "File da modificare" => "الملف المراد تعديله",
        "Apri file selezionato" => "فتح الملف المحدد",
        "Apri file con editor esterno" => "فتح الملف في المحرر الخارجي",
        "Seleziona un file disponibile." => "اختر ملفاً متاحاً.",
        "Configura prima un editor esterno nelle preferenze." => {
            "اضبط محرراً خارجياً في التفضيلات أولاً."
        }
        "Nessun file modificabile disponibile per questa selezione." => {
            "لا توجد ملفات قابلة للتعديل لهذا الاختيار."
        }
        "Salva impostazioni GUI" => "حفظ إعدادات الواجهة",
        "Ripristino default" => "استعادة الإعدادات الافتراضية",
        "Ricarica impostazioni salvate" => "إعادة تحميل الإعدادات المحفوظة",
        "Scarta le modifiche non salvate alle impostazioni GUI." => {
            "تجاهل التغييرات غير المحفوظة لإعدادات الواجهة."
        }
        "Configurazione" => "الإعدادات",
        "Elaborazione" => "المعالجة",
        "Chiavetta" => "ذاكرة USB",
        "Aiuto" => "المساعدة",
        "Profilo" => "الملف الشخصي",
        "Persone" => "الأشخاص",
        "Osservazioni" => "الملاحظات",
        "AIFA" => "AIFA",
        "Build" => "إنشاء",
        "USB" => "USB",
        "Guida" => "الدليل",
        "Build avviata…" => "بدأ الإنشاء…",
        "Finalizzazione build…" => "جارٍ إنهاء الإنشاء…",
        "Nuova sessione" => "جلسة جديدة",
        "Esci" => "خروج",
        "SaniKey-ng" => "SaniKey-ng",
        "Impossibile salvare le impostazioni personali: {detail_it}" => {
            "تعذر حفظ الإعدادات الشخصية: {detail_it}"
        }
        "Impossibile ricaricare le impostazioni personali: {detail_it}" => {
            "تعذرت إعادة تحميل الإعدادات الشخصية: {detail_it}"
        }
        "Seduta in verifica" => "جارٍ التحقق من الجلسة",
        "Le modifiche sono temporaneamente sospese; attendi il controllo degli artefatti." => {
            "التعديلات معلّقة مؤقتاً أثناء فحص الملفات الناتجة؛ يرجى الانتظار."
        }
        "La seduta può contenere selezioni, build concluse e un’immagine USB non ancora copiata." => {
            "قد تحتوي الجلسة على اختيارات وعمليات إنشاء مكتملة وصورة USB لم تُنسخ بعد."
        }
        "Le bozze Configurazione devono essere salvate o scartate prima di uscire: il testo non salvato non viene incluso." => {
            "يجب حفظ مسودات الإعدادات أو تجاهلها قبل الخروج؛ لن يُضمَّن النص غير المحفوظ."
        }
        "Esci senza salvare" => "الخروج دون حفظ",
        "Verifica o salvataggio in corso; attendi il completamento." => {
            "جارٍ التحقق أو الحفظ؛ يرجى انتظار الاكتمال."
        }
        "Riprendere la seduta salvata?" => "هل تريد استئناف الجلسة المحفوظة؟",
        "Le scelte dei conflitti saranno riapplicate solo dopo una nuova ricognizione univoca. Una copia su USB non viene considerata verificata al ripristino." => {
            "لن تُطبَّق اختيارات التعارض مجدداً إلا بعد إجراء فحص جديد بنتيجة واحدة. ولا تُعد نسخة USB موثّقة عند الاستعادة."
        }
        "Riprendi stato valido" => "استئناف الحالة المتحقق منها",
        "Inizia senza riprendere" => "البدء دون استئناف",
        "Configurazione account" => "إعدادات الحساب",
        "Sono presenti bozze non salvate: completale o scartale prima di chiudere l'editor." => {
            "توجد مسودات غير محفوظة. أكملها أو تجاهلها قبل إغلاق المحرر."
        }
        "Nota: la data importata può essere approssimata; controlla la nota e la fonte prima di escludere un punto." => {
            "ملاحظة: قد يكون التاريخ المستورد تقريبياً؛ تحقّق من الملاحظة والمصدر قبل استبعاد نقطة."
        }
        "Seduta ripresa; una bozza non salvata richiede riapertura manuale." => {
            "استؤنفت الجلسة؛ يجب إعادة فتح المسودة غير المحفوظة يدوياً."
        }
        "Seduta ripresa; scelte conflitti osservazioni da ricontrollare." => {
            "استؤنفت الجلسة؛ يجب مراجعة اختيارات تعارض الملاحظات مجدداً."
        }
        _ => return None,
    })
}
