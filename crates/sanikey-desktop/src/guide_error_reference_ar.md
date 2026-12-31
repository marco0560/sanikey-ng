# ملحق مرجع الأخطاء بالعربية

تقابل كل فقرة أدناه مجموعة المعرفات والعبارات التقنية نفسها في المرجع الإيطالي. تُحفظ هذه الصيغ حرفيًا كي يمكن مطابقتها برسالة التطبيق.

## مرجع رسائل التطبيق

اقرأ الرسالة كاملة في سياق العملية. صحّح السبب المشار إليه ثم أعد التحقق.

يعني `build.input_fingerprint_failed` تعذر التحقق من مدخلات البناء؛ افحص السبب وإتاحة مسارات المصادر والبيانات الوصفية وصلاحياتها، ثم أعد المحاولة.

المراجع التقنية لهذه الفقرة: `build.input_fingerprint_failed`

### وحدة Linux

تحقق من نقطة التركيب ونظام الملفات والهوية والمساحة المتاحة قبل المتابعة.

- إذا تطلب `usb.linux.target_directory_required`، فاختر مجلد mount حقيقيًا.
- عند `usb.linux.space_read_failed` أو `usb.linux.filesystem_metadata_required`، تحقق من mount وإمكانية الوصول إلى أدوات وبيانات نظام الملفات.
- صحّح الأحجام أو الهامش في `usb.linux.available_space_out_of_range` و`usb.linux.required_space_out_of_range` و`usb.linux.reserve_invalid`.
- حرر مساحة أو اختر وحدة أكبر عند `usb.linux.insufficient_free_space`.
- اختر الوحدة ذات UUID المضبوط إذا ظهر `usb.linux.filesystem_uuid_mismatch`، واستخدم نظام الملفات المطلوب عند `usb.linux.exfat_required`.

المراجع التقنية لهذه الفقرة: `usb.linux.target_directory_required`, `usb.linux.space_read_failed`, `usb.linux.filesystem_metadata_required`, `usb.linux.available_space_out_of_range`, `usb.linux.required_space_out_of_range`, `usb.linux.reserve_invalid`, `usb.linux.insufficient_free_space`, `usb.linux.filesystem_uuid_mismatch`, `usb.linux.exfat_required`

### النسخ

افحص المصدر والوجهة والتصادمات، ولا تعتبر النسخ ناجحًا قبل التحقق النهائي.

عند `usb.copy.linux_volume_identity_changed` أوقف العملية وأعد فحص الوحدة. افصل المسارات المشار إليها في `usb.copy.source_destination_overlap` و`usb.copy.destination_overlaps_protected_path` و`usb.copy.destination_overlaps_source_image`.

المراجع التقنية لهذه الفقرة: `usb.copy.linux_volume_identity_changed`, `usb.copy.source_destination_overlap`, `usb.copy.destination_overlaps_protected_path`, `usb.copy.destination_overlaps_source_image`

تعني `usb.copy.source_root_must_be_real_directory` و`usb.copy.source_image_not_directory` و`usb.copy.image_symlink_rejected` و`usb.copy.image_file_type_unsupported` و`usb.copy.image_size_out_of_range` أن المصدر غير صالح؛ اختر أو أنشئ مجددًا مجلدًا حقيقيًا صالحًا. تتطلب `usb.copy.destination_is_symlink` و`usb.copy.destination_not_safe_directory` و`usb.copy.destination_symlink_rejected` و`usb.copy.destination_file_type_unsupported` وجهة حقيقية مدعومة.

المراجع التقنية لهذه الفقرة: `usb.copy.source_root_must_be_real_directory`, `usb.copy.source_image_not_directory`, `usb.copy.image_symlink_rejected`, `usb.copy.image_file_type_unsupported`, `usb.copy.image_size_out_of_range`, `usb.copy.destination_is_symlink`, `usb.copy.destination_not_safe_directory`, `usb.copy.destination_symlink_rejected`, `usb.copy.destination_file_type_unsupported`

تشير `usb.copy.file_directory_collision` و`usb.copy.directory_file_collision` و`usb.copy.root_entry_collision` إلى تعارض أسماء؛ عالجه دون استبدال محتوى غير مُدار. حافظ على الملفات عند `usb.copy.root_manifest_unverified` وعالج سبب manifest أو journal غير القابل للتحقق.

المراجع التقنية لهذه الفقرة: `usb.copy.file_directory_collision`, `usb.copy.directory_file_collision`, `usb.copy.root_entry_collision`, `usb.copy.root_manifest_unverified`

يشير `usb.copy.managed_directory_invalid` إلى أن مجلد `SaniKey` أو نقاط التركيب في الجلسة غير آمنة أو يتعذر التحقق منها. راجع التفاصيل وأزل نقاط التركيب المتداخلة أو الروابط الرمزية من الوجهة ثم أعد تحديد الوحدة دون حذف بيانات غير معروفة.

المراجع التقنية لهذه الفقرة: `usb.copy.managed_directory_invalid`, `SaniKey`

عند `usb.copy.root_post_copy_verification_failed` أو `usb.copy.post_copy_checksum_failed` أو `usb.copy.checksum_differs_after_copy` أو `usb.copy.rsync_tree_mismatch` لا تعتبر النسخ ناجحًا؛ افحص الوسيط وأعد التحقق. عند `usb.copy.rsync_failed` اقرأ السبب الكامل وتحقق من mount والأذونات ثم أعد المحاولة.

المراجع التقنية لهذه الفقرة: `usb.copy.root_post_copy_verification_failed`, `usb.copy.post_copy_checksum_failed`, `usb.copy.checksum_differs_after_copy`, `usb.copy.rsync_tree_mismatch`, `usb.copy.rsync_failed`

تشير أخطاء `usb.copy.fs.*` المدرجة إلى فشل القراءة أو الإنشاء أو الاستبدال أو النسخ أو checksum أو التنظيف أو rsync. افحص mount والمسار والوصول والمساحة وسبب نظام التشغيل، ثم أعد المحاولة بعد إصلاحه. في `usb.copy.source_image_invalid` و`usb.copy.result_invalid` و`usb.copy.linux_preflight_failed` و`usb.copy.linux_final_check_failed` اقرأ السبب المتداخل والملخص. تستخدم الاستعادة الوجهة نفسها التي جرى تأكيدها.

المراجع التقنية لهذه الفقرة: `usb.copy.fs.checksum_file_unreadable`, `usb.copy.fs.checksum_read_failed`, `usb.copy.fs.copied_file_finalize_failed`, `usb.copy.fs.completed_journal_remove_failed`, `usb.copy.fs.current_directory_unreadable`, `usb.copy.fs.destination_create_failed`, `usb.copy.fs.destination_directory_create_failed`, `usb.copy.fs.destination_entry_type_unreadable`, `usb.copy.fs.destination_entry_unreadable`, `usb.copy.fs.destination_file_replace_failed`, `usb.copy.fs.destination_resolve_failed`, `usb.copy.fs.destination_unreadable`, `usb.copy.fs.file_copy_failed`, `usb.copy.fs.image_directory_create_failed`, `usb.copy.fs.image_file_unreadable`, `usb.copy.fs.manifest_path_unreadable`, `usb.copy.fs.previous_image_remove_failed`, `usb.copy.fs.root_artifact_unreadable`, `usb.copy.fs.root_journal_serialization_failed`, `usb.copy.fs.root_journal_unreadable`, `usb.copy.fs.root_journal_write_failed`, `usb.copy.fs.root_manifest_unreadable`, `usb.copy.fs.rsync_start_failed`, `usb.copy.fs.rsync_wait_failed`, `usb.copy.fs.source_entry_type_unreadable`, `usb.copy.fs.source_entry_unreadable`, `usb.copy.fs.source_file_unreadable`, `usb.copy.fs.source_image_unreadable`, `usb.copy.fs.stale_artifact_remove_failed`, `usb.copy.fs.stale_directory_remove_failed`, `usb.copy.fs.stale_file_remove_failed`, `usb.copy.fs.temporary_copy_file_create_failed`, `usb.copy.fs.temporary_file_reopen_failed`, `usb.copy.fs.temporary_file_unreadable`, `usb.copy.fs.temporary_file_unwritable`, `usb.copy.fs.temporary_file_write_failed`, `usb.copy.fs.unsafe_directory_unreadable`, `usb.copy.fs.usb_directory_create_failed`, `usb.copy.fs.volume_unreadable`, `usb.copy.source_image_invalid`, `usb.copy.result_invalid`, `usb.copy.linux_preflight_failed`, `usb.copy.linux_final_check_failed`

### صورة USB

تحقق من manifest والملفات والروابط وchecksums تحت الجذر نفسه، ثم أعد التجميع والتحقق.

تدل `usb.image.destination_must_be_absolute` و`usb.image.destination_already_exists` و`usb.image.destination_overlaps_input` و`usb.image.destination_parent_missing` و`usb.image.destination_name_missing` و`usb.image.staging_already_exists` و`usb.image.no_enabled_people` و`usb.image.duplicate_person_build` و`usb.image.person_build_missing` على شروط مسبقة غير مستوفاة. صحّح المسار أو عمليات البناء المفعلة أو staging ثم أعد التجميع.

المراجع التقنية لهذه الفقرة: `usb.image.destination_must_be_absolute`, `usb.image.destination_already_exists`, `usb.image.destination_overlaps_input`, `usb.image.destination_parent_missing`, `usb.image.destination_name_missing`, `usb.image.staging_already_exists`, `usb.image.no_enabled_people`, `usb.image.duplicate_person_build`, `usb.image.person_build_missing`

تتطلب `usb.image.root_must_be_real_directory` و`usb.image.manifest_json_invalid` و`usb.image.manifest_or_index_invalid` و`usb.image.manifest_people_missing` و`usb.image.manifest_person_id_missing` و`usb.image.manifest_person_id_invalid` و`usb.image.manifest_checksums_missing` و`usb.image.manifest_serialization_failed` و`usb.image.file_outside_root` و`usb.image.manifest_file_list_mismatch` و`usb.image.checksum_missing_or_different` إعادة إنشاء صورة والتحقق من اتساق الملفات وmanifest وchecksums ضمن جذر واحد.

المراجع التقنية لهذه الفقرة: `usb.image.root_must_be_real_directory`, `usb.image.manifest_json_invalid`, `usb.image.manifest_or_index_invalid`, `usb.image.manifest_people_missing`, `usb.image.manifest_person_id_missing`, `usb.image.manifest_person_id_invalid`, `usb.image.manifest_checksums_missing`, `usb.image.manifest_serialization_failed`, `usb.image.file_outside_root`, `usb.image.manifest_file_list_mismatch`, `usb.image.checksum_missing_or_different`

صحّح المصدر ومسار المستند عند `usb.image.document_outside_configured_source` و`usb.image.document_path_unsafe`. تعني `usb.image.dicom_viewer_manifest_invalid` و`usb.image.usb_info_serialization_failed` و`usb.image.usb_info_directory_missing` و`usb.image.required_artifact_missing` و`usb.image.frontend_index_invalid` و`usb.image.frontend_data_format_invalid` و`usb.image.frontend_json_invalid` و`usb.image.frontend_therapies_invalid` و`usb.image.frontend_local_link_missing` وجود ملفات مشتقة مفقودة أو غير صالحة؛ أعد إنشاء frontend والبيانات قبل التجميع.

المراجع التقنية لهذه الفقرة: `usb.image.document_outside_configured_source`, `usb.image.document_path_unsafe`, `usb.image.dicom_viewer_manifest_invalid`, `usb.image.usb_info_serialization_failed`, `usb.image.usb_info_directory_missing`, `usb.image.required_artifact_missing`, `usb.image.frontend_index_invalid`, `usb.image.frontend_data_format_invalid`, `usb.image.frontend_json_invalid`, `usb.image.frontend_therapies_invalid`, `usb.image.frontend_local_link_missing`

تتطلب أخطاء `usb.image.link_*` و`usb.image.percent_encoding_*` و`usb.image.export_symlink_rejected` و`usb.image.export_file_parent_missing` و`usb.image.image_symlink_rejected` و`usb.image.path_not_relative` و`usb.image.path_unsafe` روابط محلية نسبية ومسارات آمنة تحت الجذر. تشير أخطاء `usb.image.fs.*` في هذه المجموعة إلى فشل نسخ artifact أو قراءة/إنشاء ملفات البناء والتصدير وfrontend والصورة وmanifest. افحص المسار والسبب الكامل، وأصلح الوصول أو المساحة أو التعارض ثم أعد الإنشاء. أبقِ ملفات المصدر الأصلية منفصلة عن المشتقات.

المراجع التقنية لهذه الفقرة: `usb.image.link_absolute_or_external`, `usb.image.link_not_relative`, `usb.image.link_missing_or_outside_root`, `usb.image.percent_encoding_incomplete`, `usb.image.percent_encoding_invalid`, `usb.image.link_path_invalid_utf8`, `usb.image.export_symlink_rejected`, `usb.image.export_file_parent_missing`, `usb.image.image_symlink_rejected`, `usb.image.path_not_relative`, `usb.image.path_unsafe`, `usb.image.fs.artifact_copy_failed`, `usb.image.fs.asset_directory_create_failed`, `usb.image.fs.build_directory_unreadable`, `usb.image.fs.build_entry_type_unreadable`, `usb.image.fs.build_entry_unreadable`, `usb.image.fs.dicom_viewer_manifest_unreadable`, `usb.image.fs.export_directory_create_failed`, `usb.image.fs.export_directory_unreadable`, `usb.image.fs.export_entry_unreadable`, `usb.image.fs.export_file_type_unreadable`, `usb.image.fs.file_metadata_unreadable`, `usb.image.fs.frontend_data_unreadable`, `usb.image.fs.frontend_directory_create_failed`, `usb.image.fs.frontend_unreadable`, `usb.image.fs.image_directory_unreadable`, `usb.image.fs.image_finalize_failed`, `usb.image.fs.index_unreadable`, `usb.image.fs.index_write_failed`, `usb.image.fs.logo_write_failed`, `usb.image.fs.manifest_unreadable`, `usb.image.fs.manifest_write_failed`, `usb.image.fs.parent_create_failed`, `usb.image.fs.person_archive_create_failed`, `usb.image.fs.person_directory_unresolved`, `usb.image.fs.staging_create_failed`, `usb.image.fs.usb_file_read_failed`, `usb.image.fs.usb_file_unreadable`, `usb.image.fs.usb_info_write_failed`

## أخطاء ثابتة أخرى جرى التحقق منها

الإرشادات التالية تربط كل مجموعة من المعرفات بمعالجتها الخاصة. تبقى المعرفات وأسماء الحقول والأوامر والملفات كما هي في التطبيق.

### الإعدادات والملفات الشخصية

عند أخطاء `config.cwd.*` و`config.accounts.*` و`config.toml.invalid` و`config.path.*` صحّح CWD أو المسار أو القاعدة أو الوصول أو TOML. تشير `config.global.*` و`config.person.*` و`config.usb.*` و`config.field.*` و`config.fields.*` و`config.rules.*` إلى حقول أو مخطط أو معرف شخص أو UUID ناقص أو متعارض. صحّح `accounts.toml` باستخدام المفاتيح والأنواع الموثقة ومعرفات فريدة وUUID متوافق.

المراجع التقنية لهذه الفقرة: `config.cwd.unavailable`, `config.accounts.not_found`, `config.accounts.read_failed`, `config.toml.invalid`, `config.path.not_found`, `config.path.unresolvable`, `config.global.version.required`, `config.global.version.integer`, `config.person.required`, `config.person.table`, `config.person.fields_missing`, `config.person.fields.unknown`, `config.person.field.string_required`, `config.person.field.string_or_null_required`, `config.person.field.boolean`, `config.person.id.invalid`, `config.person.id.duplicate`, `config.person.selected.missing`, `config.person.usb_uuid.required`, `config.usb.enabled_uuid_conflict`, `config.usb.enabled_uuid_mismatch`, `config.field.string_required`, `config.field.string_or_null_required`, `config.fields.unknown`, `config.rules.selected_person_not_consumer`, `accounts.toml`

تعني `config.value.*` أن النوع أو الاختيار أو تنسيق اللون أو الطول أو المجال أو القائمة غير صالح. صحّح القيمة وفق رسالة الخطأ. تتطلب `config.dictionary.*` و`config.parameter_rules.common.missing` تصحيح TOML ومراجع الحساب/القاموس والقواعد المشتركة.

المراجع التقنية لهذه الفقرة: `config.value.boolean`, `config.value.choice`, `config.value.color`, `config.value.max_length`, `config.value.nonempty_string_list`, `config.value.number`, `config.value.number_range`, `config.value.positive_integer`, `config.value.string`, `config.value.string_list`, `config.value.table`, `config.dictionary.read_failed`, `config.dictionary.table`, `config.dictionary.sections_unknown`, `config.dictionary.keys.nonempty_strings`, `config.dictionary.values.nonempty_string_list`, `config.dictionary.values.nonempty_strings`, `config.dictionary.unreferenced`, `config.dictionary.candidate_not_parsed`, `config.parameter_rules.common.missing`

لاستيراد الملف (`config.profile.import.*`) استخدم مسارًا مطلقًا قابلًا للحل لملف حسابات موجود وتحقق من الوصول وTOML. للتصدير (`config.profile.export.*`) استخدم وجهة مطلقة مختلفة عن الأصل وبالقاعدة المتوقعة، مع صلاحية القراءة والكتابة. إذا اختلف التحقق، فلا تستخدم النسخة وأعد التصدير إلى مسار متاح.

المراجع التقنية لهذه الفقرة: `config.profile.import.path_must_be_absolute`, `config.profile.import.resolve_failed`, `config.profile.import.not_a_file`, `config.profile.import.read_failed`, `config.profile.export.path_must_be_absolute`, `config.profile.export.path_must_differ`, `config.profile.export.base_mismatch`, `config.profile.export.create_failed`, `config.profile.export.write_failed`, `config.profile.export.verify_read_failed`, `config.profile.export.contents_differ`, `config.profile.export.accounts_differ`

### البيانات الوصفية والملاحظات

تتطلب معرّفات `metadata.io.*` و`metadata.load.*` و`metadata.parse.*` و`metadata.candidate.*` تصحيح TOML أو المجلد أو المسار أو التخطيط المعزول أو نوع الملف المذكور. استخدم ملفات عادية مدعومة داخل مجلد metadata للشخص. يتطلب `metadata.candidate.invalid_medications_path` اختيار أو استعادة `medications.toml` في جذر مجلد metadata للشخص.

المراجع التقنية لهذه الفقرة: `metadata.io.read_failed`, `metadata.io.invalid_toml`, `metadata.io.root_table_required`, `metadata.io.record_list_required`, `metadata.load.path_not_directory`, `metadata.load.directory_unavailable`, `metadata.parse.document_tags_table_required`, `metadata.parse.summary_string_required`, `metadata.parse.exclusion_reason_unsupported`, `metadata.candidate.imported_requires_isolated_layout`, `metadata.candidate.must_be_file`, `metadata.candidate.parent_unavailable`, `metadata.candidate.outside_person_directory`, `metadata.candidate.symlink_forbidden`, `metadata.candidate.file_type_not_editable`, `metadata.candidate.invalid_medications_path`, `medications.toml`

تتطلب `metadata.value.*` الشكل أو نوع TOML المشار إليه. صحّح `metadata.validation.*` عبر مواءمة المعرفات والمراجع مع السلاسل والأدوية المحددة، وإزالة التكرار والتعارضات. عند `metadata.observations.*` تحقق من مسار مجلد الملاحظات وإمكانية الوصول إليه.

المراجع التقنية لهذه الفقرة: `metadata.value.expected_table`, `metadata.value.required_string`, `metadata.value.optional_string`, `metadata.value.optional_boolean`, `metadata.value.optional_number`, `metadata.value.string_array_required`, `metadata.value.string_array_element_required`, `metadata.validation.observation_point_unknown_series`, `metadata.validation.therapy_unknown_medication`, `metadata.validation.aifa_reference_exclusion_overlap`, `metadata.validation.aifa_reference_unknown_medication`, `metadata.validation.aifa_exclusion_unknown_medication`, `metadata.validation.duplicate_id`, `metadata.observations.directory_not_directory`, `metadata.observations.directory_read_failed`, `metadata.observations.directory_entry_failed`

تتطلب معرفات `observations.*` المدرجة تصحيح المخطط والمعرفات والمراجع والمخرجات القديمة والتعارضات، ثم إعادة التحقق والاستيراد. عند `observations.output.active_manifest_required` أنشئ أو استعد manifest النشط أولًا ثم تحقق من الهدف مجددًا. `observations.duplicate_measurements_same_day` تحذير: راجع القياسات المتعددة في اليوم نفسه ولا تحذفها آليًا. عند `observations.source.*` أو `observations.directory.*` أو `observations.file.*` صحّح مسار المصدر أو الملف أو التنسيق أو الورقة أو header أو mapping ثم أعد الاستيراد.

المراجع التقنية لهذه الفقرة: `observations.manifest.not_table`, `observations.manifest.document_not_table`, `observations.manifest.toml_invalid`, `observations.manifest.unknown_series_reference`, `observations.field.table_array`, `observations.item.must_be_table`, `observations.field.string_required`, `observations.field.string`, `observations.field.boolean`, `observations.field.numeric`, `observations.field.positive_integer`, `observations.field.string_array`, `observations.field.string_array_items`, `observations.state.not_table`, `observations.state.sources_not_table`, `observations.state.source_hash_not_string`, `observations.output.active_manifest_required`, `observations.output.path_unrecognized`, `observations.output.must_be_isolated`, `observations.output.path_invalid`, `observations.output.stale`, `observations.state.path_invalid`, `observations.state.validation_required`, `observations.import.manifest_missing`, `observations.import.stale`, `observations.series.duplicate_id`, `observations.point.duplicate_id`, `observations.series.incompatible`, `observations.reference.unknown_series`, `observations.curated_series_import_conflict`, `observations.curated_point_import_conflict`, `observations.exclusion.stale`, `observations.output.active_manifest_required`, `observations.duplicate_measurements_same_day`, `observations.source.not_found`, `observations.source.read_file_failed`, `observations.source.format_unsupported`, `observations.source.layout_unsupported`, `observations.source.columns_required`, `observations.source.column_mapping_not_string`, `observations.source.extract_not_array`, `observations.source.matrix_not_table`, `observations.source.invalid_header_rows`, `observations.source.compound_value_not_table`, `observations.source.invalid_compound_regex`, `observations.source.workbook_open_failed`, `observations.source.workbook_empty`, `observations.source.worksheet_read_failed`, `observations.directory.read_failed`, `observations.file.read_failed`

تتطلب `observations.matrix.*` و`observations.compound.*` و`observations.date.*` و`observations.number.*` تصحيح الخلايا أو date_policy أو نمط compound أو القيمة. تشير `observations.workbook.*` إلى إحداثيات أو تخطيط أو أبعاد أو تخصيص غير قابل للتمثيل؛ صحّح المصدر. تتطلب `observations.storage.*` و`metadata.observations.*` مجلد إخراج حقيقيًا ومعزولًا ومتاحًا مع مساحة كافية. لا تستنتج معنى سريريًا من تاريخ فُسّر على نحو غير متوقع.

المراجع التقنية لهذه الفقرة: `observations.matrix.value_rows_required`, `observations.matrix.invalid_value`, `observations.matrix.invalid_date`, `observations.compound.value_invalid`, `observations.date.invalid`, `observations.date.year_invalid`, `observations.date.policy_unsupported`, `observations.number.invalid`, `observations.number.not_finite`, `observations.workbook.coordinates_inconsistent`, `observations.workbook.height_unrepresentable`, `observations.workbook.width_unrepresentable`, `observations.workbook.row_index_unrepresentable`, `observations.workbook.column_index_unrepresentable`, `observations.workbook.size_unrepresentable`, `observations.workbook.dimensions_inconsistent`, `observations.workbook.allocation_rows_failed`, `observations.workbook.allocation_columns_failed`, `observations.storage.symlink_observations`, `observations.storage.symlink_output`, `observations.storage.output_not_directory`, `observations.storage.create_failed`, `observations.storage.serialize_series_failed`, `observations.storage.serialize_points_failed`, `observations.storage.write_failed`, `observations.storage.update_failed`, `metadata.observations.directory_not_directory`, `metadata.observations.directory_read_failed`, `metadata.observations.directory_entry_failed`

### AIFA والبناء

عند `aifa.curated_medication_not_found` أو `aifa.curated_medication_changed` أو `aifa.reference_changed_concurrently` أو `aifa.confirmation_medication_mismatch` أو `aifa.exclusion_medication_mismatch` أعد تحميل metadata وتحقق من مطابقة التأكيد أو الاستبعاد للدواء الصحيح. تشير أخطاء `aifa.network.*` و`aifa.search.invalid_response` إلى فشل الشبكة أو الاستجابة؛ أعد البحث ولا تؤكد نتيجة ملتبسة. يتطلب `aifa.download.response_not_pdf` ملف PDF صالحًا للدواء المؤكد.

المراجع التقنية لهذه الفقرة: `aifa.curated_medication_not_found`, `aifa.curated_medication_changed`, `aifa.reference_changed_concurrently`, `aifa.confirmation_medication_mismatch`, `aifa.exclusion_medication_mismatch`, `aifa.network.http_status`, `aifa.network.http_status_with_detail`, `aifa.network.transport_failed`, `aifa.network.response_read_failed`, `aifa.search.invalid_response`, `aifa.download.response_not_pdf`

يسرد `aifa.search.request_errors` طلبًا أو أكثر فشل؛ افحص التفاصيل وأصلح الشبكة أو الاستجابة، فالبحث غير مكتمل ما دام خطأ قائمًا. تعني `aifa.search.unavailable_detail` و`aifa.search.unavailable` أن الخدمة غير متاحة ولم يتغير أي مرجع؛ عالج السبب وأعد البحث. تعني `aifa.search.partial` أن النتائج جزئية؛ افحص التفاصيل وأعد البحث قبل إنهاء المراجعة. عند `aifa.decision.not_saved` افحص السبب الداخلي والملف الشخصي والوصول إلى مجلد metadata، ثم أعد الحفظ وتحقق من النتيجة.

المراجع التقنية لهذه الفقرة: `aifa.search.request_errors`, `aifa.search.unavailable_detail`, `aifa.search.unavailable`, `aifa.search.partial`, `aifa.decision.not_saved`

تتطلب معرّفات كتابة AIFA `aifa.*` في هذه المجموعة فحص مجلد metadata الخاص والوصول والمساحة والسبب الكامل، ثم إعادة العملية. لا تحذف الملفات ولا تستبدلها يدويًا عند فشل الكتابة.

المراجع التقنية لهذه الفقرة: `aifa.metadata_directory_create_failed`, `aifa.lock_open_failed`, `aifa.references_lock_failed`, `aifa.target_permissions_read_failed`, `aifa.temporary_file_create_failed`, `aifa.temporary_file_write_failed`, `aifa.temporary_file_sync_failed`, `aifa.temporary_permissions_read_failed`, `aifa.metadata_permissions_restore_failed`, `aifa.metadata_permissions_sync_failed`, `aifa.atomic_replacement_failed`, `aifa.unique_temporary_file_unavailable`, `aifa.references_serialization_failed`, `aifa.leaflet_directory_create_failed`, `aifa.leaflet_replacement_failed`, `aifa.rcp_replacement_failed`, `aifa.download_manifest_directory_create_failed`, `aifa.download_manifest_serialization_failed`, `aifa.download_manifest_write_failed`

عند `build.preflight_metadata_missing` أعد preflight واحتفظ بالتقرير إذا استمر الخطأ؛ صحّح ساعة النظام عند `build.system_clock_invalid`. يتطلب `build.extracted_text_unavailable` تشغيل `build-patient` أولًا، ويتطلب `build.extracted_text_stale` إعادة تشغيله. صحّح تعارض أو مطابقة السلاسل عند `build.parameter_series_*`. أصلح `medication_leaflets.toml` عند `build.therapy_aifa_reference_missing`. في أخطاء تنزيل FI/RCP (`build.aifa_*`) اقرأ الأسباب المتداخلة وتحقق من الدواء واستجابة AIFA. افحص السبب التقني وأعد الإنشاء عند `build.extraction_cache_serialization_failed` أو `build.json_serialization_failed`. عالج المسار أو الوصول أو المساحة عند `build.filesystem_operation_failed`.

المراجع التقنية لهذه الفقرة: `build.preflight_metadata_missing`, `build.system_clock_invalid`, `build.extracted_text_unavailable`, `build-patient`, `build.extracted_text_stale`, `build-patient`, `build.parameter_series_incompatible`, `build.parameter_series_ambiguous`, `build.therapy_aifa_reference_missing`, `medication_leaflets.toml`, `build.aifa_documents_missing_after_download`, `build.aifa_leaflet_download_failed`, `build.aifa_leaflet_failure_detail`, `build.aifa_leaflet_failure_detail_with_next`, `build.extraction_cache_serialization_failed`, `build.json_serialization_failed`, `build.filesystem_operation_failed`

### المعلمات وقاعدة البيانات والتصدير

صحّح الملف أو الجدول أو المفاتيح أو الأنواع في `parameter_rules.file.*` و`parameter_rules.toml.*` و`parameter_rules.common.*` و`parameter_rules.discovery.*` و`parameter_rules.parameters.*` و`parameter_rules.rule.*` و`parameter_rules.field.*` و`parameter_rules.fields.*` و`parameter_rules.string.*`. وعند `parameter_rules.term.*` أو `parameter_rules.number_formats.*` أو `parameter_rules.unit_policy.*` أو `parameter_rules.value_type.*` أو `parameter_rules.assumed_unit.*` أو `parameter_rules.range.*` أو `parameter_rules.conversions.*` أو `parameter_rules.conversion.*` أو `parameter_rules.integer.*` أو `parameter_rules.decimal.*` أو `parameter_rules.number.*` صحّح المصطلح أو الوحدة أو التحويل أو النطاق أو القيمة وفق النص الكامل. تتطلب `parameter_slices.discovery.*` قيمًا موجبة وأن يكون الحد الأقصى على الأقل الحد الأدنى.

المراجع التقنية لهذه الفقرة: `parameter_rules.file.read_failed`, `parameter_rules.file.invalid`, `parameter_rules.toml.invalid`, `parameter_rules.common.missing`, `parameter_rules.discovery.table`, `parameter_rules.discovery.max_length_below_minimum`, `parameter_rules.parameters.table`, `parameter_rules.rule.table`, `parameter_rules.field.required`, `parameter_rules.fields.unknown`, `parameter_rules.string.required`, `parameter_rules.string_array.required`, `parameter_rules.enabled.boolean`, `parameter_rules.term.unknown`, `parameter_rules.number_formats.invalid`, `parameter_rules.unit_policy.unsupported`, `parameter_rules.value_type.unsupported`, `parameter_rules.assumed_unit.required`, `parameter_rules.range.reversed`, `parameter_rules.conversions.array`, `parameter_rules.conversion.invalid`, `parameter_rules.integer.positive`, `parameter_rules.integer.limit_exceeded`, `parameter_rules.decimal.precision_exceeded`, `parameter_rules.number.finite`, `parameter_slices.discovery.min_label_length_positive`, `parameter_slices.discovery.max_label_length_at_least_minimum`, `parameter_slices.discovery.max_label_words_positive`, `parameter_slices.discovery.proposal_thresholds_positive`

تحدد `database.sqlite.*` مرحلة SQLite الفاشلة؛ عالج سبب SQLite أو نظام التشغيل وسجل البيانات ثم أعد الإنشاء. يتطلب `database.sqlite.duplicate_document_id` معرفات إدخال فريدة. تشير `database.dicom.*_out_of_range` إلى عدد أو manifest غير قابل للتمثيل؛ صحّح القيمة.

المراجع التقنية لهذه الفقرة: `database.sqlite.create_parent`, `database.sqlite.open_temporary`, `database.sqlite.enable_foreign_keys`, `database.sqlite.begin_transaction`, `database.sqlite.create_schema`, `database.sqlite.commit_transaction`, `database.sqlite.finalize`, `database.sqlite.index_document_fts`, `database.sqlite.insert_dicom_study`, `database.sqlite.insert_document`, `database.sqlite.insert_extracted_text`, `database.sqlite.insert_medication`, `database.sqlite.insert_observation`, `database.sqlite.insert_observation_point`, `database.sqlite.insert_observation_series`, `database.sqlite.insert_problem`, `database.sqlite.insert_procedure`, `database.sqlite.insert_therapy`, `database.sqlite.insert_timeline_event`, `database.sqlite.duplicate_document_id`, `database.dicom.viewer_count_out_of_range`, `database.dicom.warning_count_out_of_range`, `database.dicom.instance_count_out_of_range`

تحقق من الملف والمسار والأذونات عند `exports.search_index.read_size` و`exports.markdown.read_source`. افحص نوع وقيمة الإدخال عند `exports.json.serialize` و`exports.javascript.serialize` و`exports.javascript.serialize_key`. عالج المسار والوصول والمساحة عند `exports.filesystem.*` ثم أعد التصدير.

المراجع التقنية لهذه الفقرة: `exports.search_index.read_size`, `exports.markdown.read_source`, `exports.json.serialize`, `exports.javascript.serialize`, `exports.javascript.serialize_key`, `exports.filesystem.create_parent`, `exports.filesystem.write`

تأكد من إمكان إنشاء `reports` و`exports` و`web/data` في وجهة البناء عند `parameters.report.directory_create`. تشير `parameters.report.write` و`parameters.report.json_write` إلى فشل كتابة التقرير؛ افحص المسار والوصول والمساحة. عند `parameters.report.json_encode` أو `parameters.report.javascript_encoding` احتفظ بالتفصيل وأصلح الإدخال ثم أعد البناء؛ لا تعدّل المخرجات يدويًا.

المراجع التقنية لهذه الفقرة: `parameters.report.directory_create`, `reports`, `exports`, `web/data`, `parameters.report.write`, `parameters.report.json_write`, `parameters.report.json_encode`, `parameters.report.javascript_encoding`

### المحرر وDICOM والمخرجات المشتقة

صحّح المسار والاسم وUTF-8 وTOML أو استخدم ملفًا عاديًا متاحًا عند أخطاء `editor.path.*` و`editor.draft_path.*` و`editor.file.*` و`editor.draft.*`. تتطلب `editor.file.changed_*` و`editor.file.appeared_during_create` إعادة التحميل والمقارنة قبل التطبيق. عند أخطاء `editor.file.permissions_*` و`editor.file.atomic_replace_failed` و`editor.temp_file.*` افحص سبب النظام والوصول والمساحة وأعد العملية من المحرر. صحّح القفل أو انتظر العملية المتزامنة عند `editor.lock.*`. تتطلب أخطاء `editor.private_draft.*` و`editor.saved_draft.*` مسودة خاصة عادية بترميز UTF-8 وTOML صالح؛ صححها أو أزلها من التطبيق.

المراجع التقنية لهذه الفقرة: `editor.path.parent_missing`, `editor.draft_path.parent_missing`, `editor.path.invalid_name`, `editor.path.parent_unavailable`, `editor.file.invalid_utf8`, `editor.draft.invalid_toml`, `editor.file.read_failed`, `editor.file.target_not_regular`, `editor.file.inspect_read_failed`, `editor.file.changed_since_open`, `editor.file.changed_during_edit`, `editor.file.appeared_during_create`, `editor.file.permissions_check_failed`, `editor.file.permissions_preserve_failed`, `editor.file.permissions_restore_failed`, `editor.file.permissions_sync_failed`, `editor.file.atomic_replace_failed`, `editor.temp_file.create_failed`, `editor.temp_file.write_failed`, `editor.temp_file.sync_failed`, `editor.temp_file.permissions_read_failed`, `editor.lock.not_regular`, `editor.lock.inspect_failed`, `editor.lock.protect_failed`, `editor.lock.acquire_failed`, `editor.private_draft.create_failed`, `editor.private_draft.write_failed`, `editor.private_draft.sync_failed`, `editor.private_draft.save_failed`, `editor.saved_draft.not_regular`, `editor.saved_draft.inspect_failed`, `editor.saved_draft.invalid`, `editor.saved_draft.invalid_utf8`, `editor.saved_draft.remove_failed`, `editor.saved_draft.open_failed`, `editor.saved_draft.permissions_not_private`, `editor.saved_draft.read_failed`

تحقق من العملية الخارجية واستورد المسودة صراحةً عند `config_editor.external_editor.poll_failed`. احفظ المسودات أو تخلص منها قبل الاستعادة عند `config_editor.draft.restore_unsaved_changes`. تعني `config_editor.draft.no_saved_draft` و`config_editor.draft.no_active_version` عدم وجود شيء لاستعادته. أكمل الحقول أو صحّح TOML أو انتظر العملية واحفظ المسودات وعالج التغييرات الخارجية قبل التطبيق عند أخطاء `config_editor.apply.*`. اختر خطًا متاحًا أو الافتراضي عند `desktop.settings.font_unreadable`. افحص `settings.toml` والمسار والوصول عند أخطاء إعدادات `desktop.settings.*`.

المراجع التقنية لهذه الفقرة: `config_editor.external_editor.poll_failed`, `config_editor.draft.restore_unsaved_changes`, `config_editor.draft.no_saved_draft`, `config_editor.draft.no_active_version`, `config_editor.apply.incomplete_form_inputs`, `config_editor.apply.invalid_toml_syntax`, `config_editor.apply.context_not_ready`, `desktop.settings.font_unreadable`, `desktop.settings.load_failed`, `desktop.settings.reload_failed`, `desktop.settings.save_failed`, `settings.toml`

عند `dicom.filesystem.*` اقرأ المسار وسبب نظام التشغيل، وأصلح الوصول أو المساحة أو التعارض ثم أعد الإنشاء؛ تبقى الملفات الأصلية منفصلة. صحّح حالة التسلسل عند `dicom.manifest.serialize` واستخدم مجلدًا عاديًا مدعومًا عند `dicom.output.unsupported_kind`. تشير `containers.filesystem.*` إلى مشكلة مسار البناء أو staging؛ تحقق من انتهاء البناء الآخر عند فشل القفل. صحّح الحالة وأعد staging أو البناء عند `containers.manifest.serialize`.

المراجع التقنية لهذه الفقرة: `dicom.filesystem.create_media`, `dicom.filesystem.create_previews`, `dicom.filesystem.write_preview_page`, `dicom.filesystem.remove_previous_output`, `dicom.filesystem.replace_previous_output`, `dicom.filesystem.inspect_output_path`, `dicom.filesystem.create_output_directory`, `dicom.filesystem.create_manifest_directory`, `dicom.filesystem.write_manifest`, `dicom.manifest.serialize`, `dicom.output.unsupported_kind`, `containers.filesystem.create_build_directory`, `containers.filesystem.open_lock`, `containers.filesystem.acquire_lock`, `containers.filesystem.replace_staging`, `containers.filesystem.create_staging`, `containers.filesystem.create_container_staging`, `containers.filesystem.read_container_staging`, `containers.filesystem.read_member_metadata`, `containers.filesystem.create_manifests`, `containers.filesystem.write_manifest`, `containers.manifest.serialize`

تحقق من سبب نظام التشغيل والمسار والوصول والمساحة عند `office.filesystem.create_conversion_directory` و`office.filesystem.create_temporary_workspace` و`office.filesystem.create_derived_directory` و`office.filesystem.save_derived_pdf`. تعني `office.filesystem.exhausted_temporary_workspace_names` حدوث 100 تصادم لأسماء مؤقتة؛ عالج التصادم واختر parent مؤقتًا متاحًا دون حذف مجلدات غير معروفة.

المراجع التقنية لهذه الفقرة: `office.filesystem.create_conversion_directory`, `office.filesystem.create_temporary_workspace`, `office.filesystem.create_derived_directory`, `office.filesystem.save_derived_pdf`, `office.filesystem.exhausted_temporary_workspace_names`

صحّح الجذر أو المسار عند `inventory.source_path_outside_root`، وارفض أو صحح الأرشيف غير الآمن عند `inventory.staged_member_outside_root`. تحقق من المسار والجهاز والأذونات وأعد المسح عند `inventory.filesystem_operation_failed`. عالج المسار أو الأذونات أو المساحة عند `frontend.filesystem_error`. الخطأ `desktop.build.patient_failed` غلاف؛ طبّق العلاج على السبب الداخلي `detail`.

المراجع التقنية لهذه الفقرة: `inventory.source_path_outside_root`, `inventory.staged_member_outside_root`, `inventory.filesystem_operation_failed`, `frontend.filesystem_error`, `desktop.build.patient_failed`, `detail`

### أخطاء بلا معرّف ثابت

#### نسخ USB

تعني `impossibile creare una directory USB` و`directory USB non sicura o non leggibile` تعذر إنشاء وجهة حقيقية أو فتحها. تحقق من mount والوصول، وأن المسار ليس symlink، ومن المساحة؛ أعد اختيار الوحدة إذا لم تكن الوجهة صحيحة.

المراجع التقنية لهذه الفقرة: `impossibile creare una directory USB`, `directory USB non sicura o non leggibile`

تعني `volume USB non leggibile` تعذر حل جذر الوحدة أو قراءته. تحقق من استمرار تركيب الوحدة وإمكانية الوصول إليها، وأعد اختيارها إذا تغيرت هويتها.

المراجع التقنية لهذه الفقرة: `volume USB non leggibile`

تشير `manifest USB root non leggibile` و`artefatto USB root dichiarato nel manifest non leggibile` و`percorso USB dichiarato nel manifest non leggibile` إلى تعذر قراءة manifest سابق أو ملف معلن أو أحد مكونات المسار. افحص الوحدة وتطابق الملفات مع manifest؛ لا تعدّل الملفات يدويًا، ثم أعد التحقق أو النسخ بعد إصلاح الوصول.

المراجع التقنية لهذه الفقرة: `manifest USB root non leggibile`, `artefatto USB root dichiarato nel manifest non leggibile`, `percorso USB dichiarato nel manifest non leggibile`

تعني `impossibile rimuovere un artefatto USB obsoleto` و`impossibile rimuovere journal USB completato` و`impossibile rimuovere la vecchia immagine SaniKey` فشل التنظيف النهائي. تحقق من عدم استخدام عملية أخرى للوحدة ومن إمكانية الوصول إلى الملفات؛ أعد النسخ وافحص نتيجته. لا تزل عناصر غير معروفة من الجذر.

المراجع التقنية لهذه الفقرة: `impossibile rimuovere un artefatto USB obsoleto`, `impossibile rimuovere journal USB completato`, `impossibile rimuovere la vecchia immagine SaniKey`

تتعلق `journal USB root non leggibile` و`serializzazione journal USB root fallita` و`scrittura journal USB root fallita` بسجل الاستئناف الآمن للنسخ. تحقق من الوصول والمساحة واستقرار الوحدة، واحتفظ بالسجل وأعد العملية بعد معالجة السبب. إذا تكرر الفشل احتفظ بالتفاصيل للتشخيص.

المراجع التقنية لهذه الفقرة: `journal USB root non leggibile`, `serializzazione journal USB root fallita`, `scrittura journal USB root fallita`

تعني `file temporaneo non scrivibile` و`file temporaneo non rileggibile` و`file temporaneo non leggibile` تعذر كتابة الملف المؤقت أو قراءته للتحقق. افحص الوصول والمساحة على الوحدة وأعد النسخ؛ لا تعتبر النتيجة متحققة إذا فشل الفحص.

المراجع التقنية لهذه الفقرة: `file temporaneo non scrivibile`, `file temporaneo non rileggibile`, `file temporaneo non leggibile`

#### التحقق من USB على Windows وmacOS

لم تُؤهّل عمليات التحقق الأصلية على Windows وmacOS كسير عمل كامل. تشير `lettura del volume Windows fallita: …` و`lettura del volume USB macOS fallita: …` إلى خطأ متغير في فحص الوحدة. تحقق من الوصول واحتفظ بالسبب الكامل للتشخيص؛ البادئة تحدد المنصة.

المراجع التقنية لهذه الفقرة: `lettura del volume Windows fallita: …`, `lettura del volume USB macOS fallita: …`

صحّح `min_free_space_mb` في الملف الشخصي عند `margine minimo dello spazio USB non valido`. تشير `spazio richiesto per l'export USB fuori intervallo` إلى تجاوز الصورة والهامش للقيمة الممكنة؛ قلل الحجم أو الهامش. حرر مساحة أو اختر وحدة أكبر عند `target USB Windows con spazio libero insufficiente` أو `target USB macOS con spazio libero insufficiente`.

المراجع التقنية لهذه الفقرة: `margine minimo dello spazio USB non valido`, `min_free_space_mb`, `spazio richiesto per l'export USB fuori intervallo`, `target USB Windows con spazio libero insufficiente`, `target USB macOS con spazio libero insufficiente`

تعني `Volume GUID del target USB Windows non corrispondente` و`VolumeUUID macOS del target non corrispondente` أن الهوية المكتشفة تختلف عن المضبوطة؛ تحقق من الوحدة وحدّث المعرّف في الملف الشخصي باتساق. وحّد UUID للأشخاص المفعّلين عند اختلاف معرفاتهم. عند `il filesystem del volume USB Windows deve essere exFAT` أو `il filesystem del volume USB macOS deve essere exFAT` استخدم exFAT إذا كان `require_exfat` مفعّلًا. هذه الرسائل لا تثبت تأهيل workflow على المنصتين.

المراجع التقنية لهذه الفقرة: `Volume GUID del target USB Windows non corrispondente`, `VolumeUUID macOS del target non corrispondente`, `le persone abilitate configurano Volume GUID Windows differenti`, `le persone abilitate configurano VolumeUUID macOS differenti`, `il filesystem del volume USB Windows deve essere exFAT`, `il filesystem del volume USB macOS deve essere exFAT`, `require_exfat`

#### وقت الملاحظة وفترتها

تعني `orari discordanti tra le colonne date e local_time` أن التاريخ ذي الوقت الصريح والعمود `local_time` يصفان وقتين مختلفين. صحّح المصدر ليتطابقا أو أزل العمود المكرر إذا كان المصدر يحتوي الوقت الصحيح.

المراجع التقنية لهذه الفقرة: `orari discordanti tra le colonne date e local_time`, `local_time`

تعني `fascia oraria non riconosciuta nella colonna time_of_day` قيمة غير مسموحة. صحح الخلية أو mapping باستخدام `morning`/`mattina` أو `midday`/`mezzogiorno` أو `evening`/`sera`.

المراجع التقنية لهذه الفقرة: `fascia oraria non riconosciuta nella colonna time_of_day`, `morning`, `mattina`, `midday`, `mezzogiorno`, `evening`, `sera`

تشير `orario locale non valido nella colonna local_time` و`orario o fascia del punto importato non valido in …` و`orario o fascia dell'osservazione non valido in …` إلى وقت أو فترة غير صالحة. يجب أن يكون `local_time` بصيغة `HH:MM` أو `HH:MM:SS`، مع ساعة 00–23 ودقائق/ثوانٍ 00–59؛ الفترات المقبولة هي `morning` و`midday` و`evening`. صحح الحقل وأعد الاستيراد أو التحميل؛ لا تخترع وقتًا مفقودًا.

المراجع التقنية لهذه الفقرة: `orario locale non valido nella colonna local_time`, `orario o fascia del punto importato non valido in …`, `orario o fascia dell'osservazione non valido in …`, `local_time`, `HH:MM`, `HH:MM:SS`, `morning`, `midday`, `evening`

#### إنشاء TXT وقاعدة البيانات والمستندات

يتعلق `impossibile aggiornare i PDF Office derivati` بإزالة المشتقات السابقة، ويتعلق `impossibile leggere il documento TXT` بقراءة المصدر. تحقق من إمكانية الوصول إلى المسار ومن عدم استخدام عملية أخرى للملف، ثم أصلح المصدر أو الوصول وأعد البناء.

المراجع التقنية لهذه الفقرة: `impossibile aggiornare i PDF Office derivati`, `impossibile leggere il documento TXT`

تشير رسائل `impossibile creare la directory SQLite` و`impossibile creare il database SQLite temporaneo` و`impossibile attivare le chiavi esterne` و`impossibile iniziare la transazione` و`impossibile creare lo schema TXT` و`impossibile inserire il documento TXT` و`impossibile salvare il testo TXT` و`impossibile salvare la provenienza delle pagine` و`impossibile indicizzare il testo TXT` و`impossibile confermare il database SQLite` إلى فشل مرحلة إنشاء أو كتابة قاعدة البيانات. اقرأ المسار والسبب، وافحص المدخلات والوجهة والمساحة ثم أعد البناء؛ لا تستبدل قاعدة البيانات يدويًا.

المراجع التقنية لهذه الفقرة: `impossibile creare la directory SQLite`, `impossibile creare il database SQLite temporaneo`, `impossibile attivare le chiavi esterne`, `impossibile iniziare la transazione`, `impossibile creare lo schema TXT`, `impossibile inserire il documento TXT`, `impossibile salvare il testo TXT`, `impossibile salvare la provenienza delle pagine`, `impossibile indicizzare il testo TXT`, `impossibile confermare il database SQLite`

تعني `numero pagina fuori intervallo SQLite` و`offset pagina fuori intervallo SQLite` أن رقم الصفحة أو الموضع غير قابل للتمثيل. احتفظ بالتقرير وافحص المستند والاستخراج؛ إذا استمر الخطأ فأبلغ عن السبب دون تعديل قاعدة البيانات المنشأة.

المراجع التقنية لهذه الفقرة: `numero pagina fuori intervallo SQLite`, `offset pagina fuori intervallo SQLite`

تعني `impossibile verificare il database precedente` و`impossibile conservare il database precedente` و`impossibile installare il database generato` فشل استبدال قاعدة البيانات. يوضح التفصيل أحيانًا إن كانت السابقة قد استُعيدت. لا تحذف قاعدة البيانات أو نسخة الاستعادة يدويًا؛ افحص الرسالة والوصول وأعد البناء بعد إصلاح السبب.

المراجع التقنية لهذه الفقرة: `impossibile verificare il database precedente`, `impossibile conservare il database precedente`, `impossibile installare il database generato`

تتطلب `il percorso del database non è un file regolare: …` وجهة قاعدة بيانات هي ملف عادي لا مجلدًا أو رابطًا. تشير `impossibile serializzare il catalogo documenti: …` إلى فشل ترميز الفهرس؛ احتفظ بالتفصيل وأعد البناء بعد تصحيح الإدخال أو الحالة. عند `documento fuori dalla directory sorgente …` أو `percorso documento relativo non valido: …` صحّح الملف الشخصي ومسار المصدر ليقع المستند تحت جذر documents وبمسار نسبي صالح.

المراجع التقنية لهذه الفقرة: `il percorso del database non è un file regolare: …`, `impossibile serializzare il catalogo documenti: …`, `documento fuori dalla directory sorgente …`, `percorso documento relativo non valido: …`

تتعلق `impossibile creare la directory dei documenti` و`impossibile copiare il documento sorgente` و`impossibile creare la directory di output` و`impossibile scrivere l'artefatto` بإنشاء الصفحات أو النسخ أو المخرجات المحلية. تحقق من الوصول والمساحة، وصحح المسار أو الأذونات ثم أعد البناء.

المراجع التقنية لهذه الفقرة: `impossibile creare la directory dei documenti`, `impossibile copiare il documento sorgente`, `impossibile creare la directory di output`, `impossibile scrivere l'artefatto`

#### مسارات الخصوصية

تعني `root del repository non risolvibile …` تعذر حل جذر المستودع؛ افتح المستودع الصحيح وافحص المسار. تشير `<persona>.<campo> non risolvibile …` إلى `source_documents` أو `metadata_directory` أو `local_build`؛ صحّح المسار وتأكد من وجود الوجهة أو إمكانية حلها. تعني `<persona>.<campo> punta dentro contenuto versionato del repository: …` أن المسار يقع في محتوى مُدار بالإصدارات؛ انقل الوجهة إلى مساحة محلية مناسبة ولا تضف بيانات خاصة للمستودع.

المراجع التقنية لهذه الفقرة: `root del repository non risolvibile …`, `<persona>.<campo> non risolvibile …`, `source_documents`, `metadata_directory`, `local_build`, `<persona>.<campo> punta dentro contenuto versionato del repository: …`

#### التحقق من مسودات الإعدادات

تعني `Ricaricare un profilo valido prima di validare il dizionario` و`Ricaricare un profilo valido prima di validare le regole` و`Ricaricare un profilo valido prima di modificare i metadati` اعتماد المسودة على ملف غير محمّل أو غير صالح؛ صحّح أو افتح ملفًا صالحًا ثم أعد التحقق. تتطلب `Selezionare una persona prima di validare le regole` و`Selezionare una persona valida prima di modificare i metadati` اختيار الشخص المقصود.

المراجع التقنية لهذه الفقرة: `Ricaricare un profilo valido prima di validare il dizionario`, `Ricaricare un profilo valido prima di validare le regole`, `Ricaricare un profilo valido prima di modificare i metadati`, `Selezionare una persona prima di validare le regole`, `Selezionare una persona valida prima di modificare i metadati`

تشير `Impossibile risolvere il percorso candidato metadata` و`Impossibile risolvere la directory metadata selezionata` و`Impossibile risolvere il percorso candidato` و`Il file non appartiene alla directory metadata selezionata` إلى مسار غير قابل للحل أو خارج مجلد metadata للشخص. تحقق من وجود الملف داخله وأعد تحميل السياق إذا تغير المجلد. تعني `Il percorso metadata selezionato non corrisponde al ruolo del documento` أن الملف لا يطابق نوع المستند الجاري تحريره؛ اختر الملف المناسب قبل التطبيق.

المراجع التقنية لهذه الفقرة: `Impossibile risolvere il percorso candidato metadata`, `Impossibile risolvere la directory metadata selezionata`, `Impossibile risolvere il percorso candidato`, `Il file non appartiene alla directory metadata selezionata`, `Il percorso metadata selezionato non corrisponde al ruolo del documento`

#### تصدير TXT تجريبي: manifest وchecksum والروابط

تعني `manifest non leggibile` و`manifest JSON non valido` و`versione manifest non supportata` و`elenco persone non valido nel manifest` و`id persona mancante nel manifest` و`id persona non valido nel manifest` و`il campione TXT richiede una sola persona` و`tabella checksum non valida nel manifest` أن manifest مفقود أو مشوه أو مخالف للمخطط. أعد إنشاء التصدير التجريبي من ملف صالح لشخص واحد، ولا تصلح manifest أو checksums يدويًا.

المراجع التقنية لهذه الفقرة: `manifest non leggibile`, `manifest JSON non valido`, `versione manifest non supportata`, `elenco persone non valido nel manifest`, `id persona mancante nel manifest`, `id persona non valido nel manifest`, `il campione TXT richiede una sola persona`, `tabella checksum non valida nel manifest`

تعني `indice principale mancante` و`link alla pagina persona mancante dall'indice` و`artefatto richiesto mancante: …` غياب الفهرس أو الرابط أو ملف مطلوب. يشير `impossibile serializzare il manifest: …` إلى فشل إنشائه. أعد إنشاء التصدير التجريبي ثم تحقق منه قبل الاستخدام.

المراجع التقنية لهذه الفقرة: `indice principale mancante`, `link alla pagina persona mancante dall'indice`, `artefatto richiesto mancante: …`, `impossibile serializzare il manifest: …`

تشير `indice principale non leggibile` و`dati documenti non leggibili` و`pagina non leggibile` إلى فشل الوصول لصفحات أو بيانات التصدير. وتشير `directory export non leggibile` و`elemento export non leggibile` و`tipo elemento export non leggibile` إلى تعذر تعداد المجلد أو قراءة نوع العنصر؛ تعني `file export non leggibile` تعذر فتح ملف. افحص المسار والأذونات وسلامة الوحدة والتصدير، وأصلح الملفات التالفة ثم أعد التحقق. تعني `impossibile calcolare SHA-256` فشل قراءة أثناء حساب checksum؛ افحص الملف وأعد التحقق الكامل.

المراجع التقنية لهذه الفقرة: `indice principale non leggibile`, `dati documenti non leggibili`, `pagina non leggibile`, `directory export non leggibile`, `elemento export non leggibile`, `tipo elemento export non leggibile`, `file export non leggibile`, `impossibile calcolare SHA-256`

تعني `checksum non testuale nel manifest` و`checksum mancante o non coincidente: …` و`insieme file diverso dal manifest` عدم تطابق التجزئات أو قائمة الملفات مع المخرجات. أعد التصدير وتحقق من مجموعة الملفات كلها؛ لا تعتمد تصديرًا عُدّل يدويًا.

المراجع التقنية لهذه الفقرة: `checksum non testuale nel manifest`, `checksum mancante o non coincidente: …`, `insieme file diverso dal manifest`

تشير `JSON documenti non valido: …` و`elenco documenti non valido` و`href documento mancante` و`href non relativo non ammesso: …` و`documento linkato mancante: …` و`link assente dalla pagina: …` إلى عدم اتساق بيانات المستندات وروابط HTML. تحقق أن كل `href` نسبي ويشير إلى ملف داخل `documents/`، ثم أعد التصدير والتحقق.

المراجع التقنية لهذه الفقرة: `JSON documenti non valido: …`, `elenco documenti non valido`, `href documento mancante`, `href non relativo non ammesso: …`, `documento linkato mancante: …`, `link assente dalla pagina: …`, `href`, `documents/`

تشير `encoding percent incompleto nel link` و`encoding percent non valido nel link` و`percorso UTF-8 non valido nel link` إلى escape ناقص أو غير سداسي عشري أو نص مفكوك ليس UTF-8؛ صحّح مرجع المستند وأعد التصدير. تعني `percorso export non relativo: …` أو `percorso export non sicuro: …` أو `percorso export fuori dalla radice: …` أو `link simbolico non ammesso nell'export: …` مسارًا مطلقًا أو غير آمن أو خارج الجذر أو symlink. استخدم مسارات نسبية عادية تحت الجذر دون symlink.

المراجع التقنية لهذه الفقرة: `encoding percent incompleto nel link`, `encoding percent non valido nel link`, `percorso UTF-8 non valido nel link`, `percorso export non relativo: …`, `percorso export non sicuro: …`, `percorso export fuori dalla radice: …`, `link simbolico non ammesso nell'export: …`

#### حالة GUI

تتطلب رسائل `Salva le bozze modificate … prima di cambiare profilo` و`Salva o scarta le bozze … prima di salvare la seduta` و`Salva o scarta le bozze … prima di chiudere` حفظ المسودات أو التخلص منها في الإعدادات. عند `Il profilo o il dizionario sono cambiati esternamente …` احفظ أو تخلص من المسودات وأعد تحميل السياق. ينطبق ذلك على `Salva le altre bozze prima di ricaricare il profilo`. يتطلب `Apri un profilo prima di salvare la seduta` فتح ملف أولًا. انتظر انتهاء العملية أو بلوغ نقطة آمنة عند `Attendo la fine dell'operazione prima di iniziare una nuova sessione` و`Annullamento richiesto; attendo il punto sicuro`.

المراجع التقنية لهذه الفقرة: `Salva le bozze modificate … prima di cambiare profilo`, `Salva o scarta le bozze … prima di salvare la seduta`, `Salva o scarta le bozze … prima di chiudere`, `Il profilo o il dizionario sono cambiati esternamente …`, `Salva le altre bozze prima di ricaricare il profilo`, `Apri un profilo prima di salvare la seduta`, `Attendo la fine dell'operazione prima di iniziare una nuova sessione`, `Annullamento richiesto; attendo il punto sicuro`

تشير `Verifica del salvataggio della seduta in corso…` و`Salvataggio privato della seduta in corso…` إلى عملية جارية؛ انتظر. تعني `Il worker del salvataggio si è interrotto` و`Salvataggio seduta fallito: …` و`Il salvataggio della seduta non supera la verifica` أن الحالة لم تُحفظ أو لم تُستعد؛ اقرأ التفاصيل وأعد الحفظ بعد معالجة السبب. تؤكد `Seduta salvata in modo privato…` نجاح الحفظ.

المراجع التقنية لهذه الفقرة: `Verifica del salvataggio della seduta in corso…`, `Salvataggio privato della seduta in corso…`, `Il worker del salvataggio si è interrotto`, `Salvataggio seduta fallito: …`, `Il salvataggio della seduta non supera la verifica`, `Seduta salvata in modo privato…`

تتطلب `Attendi la conclusione dell’operazione attiva prima di salvare la seduta` انتظار worker ثم إعادة الحفظ. عند `Salva o scarta le bozze prima di chiudere l'editor di configurazione` عالج المسودات قبل إغلاق المحرر. تشير `Chiusura in attesa: annullamento richiesto al worker; attendo il completamento` إلى انتظار نقطة آمنة؛ انتظر قبل الإغلاق أو إعادة فتح التطبيق.

المراجع التقنية لهذه الفقرة: `Attendi la conclusione dell’operazione attiva prima di salvare la seduta`, `Salva o scarta le bozze prima di chiudere l'editor di configurazione`, `Chiusura in attesa: annullamento richiesto al worker; attendo il completamento`

تشير `Controllo privacy, metadati, documenti e duplicati…` إلى preflight جارٍ. تتطلب `Seleziona almeno una persona prima di avviare la build` و`Ricarica il profilo prima di avviare la build` و`Completa tutti i percorsi … prima del preflight` اختيار شخص أو تحديث الملف أو إكمال المسارات، ثم إعادة الفحص. راجع الأعداد والتعارضات في نتائج preflight والاستيراد. عند `Preflight fallito: …` أو `Importazione osservazioni fallita: …` اقرأ الرمز والسبب الداخلي وطبّق المعالجة عليه.

المراجع التقنية لهذه الفقرة: `Controllo privacy, metadati, documenti e duplicati…`, `Seleziona almeno una persona prima di avviare la build`, `Ricarica il profilo prima di avviare la build`, `Completa tutti i percorsi … prima del preflight`, `Preflight fallito: …`, `Importazione osservazioni fallita: …`

تتطلب `Seleziona almeno una persona prima di importare le osservazioni` و`Seleziona almeno una persona prima di rivedere i farmaci AIFA` تفعيل شخص واحد على الأقل. تتطلب `Completa tutte le build selezionate prima di preparare l'immagine USB` إنهاء كل builds المفعّلة قبل التجميع. عند `Conferma l'avviso e digita l'identificatore completo del dispositivo` اقرأ التحذير واكتب معرف الجهاز المعروض حرفيًا قبل المتابعة.

المراجع التقنية لهذه الفقرة: `Seleziona almeno una persona prima di importare le osservazioni`, `Seleziona almeno una persona prima di rivedere i farmaci AIFA`, `Completa tutte le build selezionate prima di preparare l'immagine USB`, `Conferma l'avviso e digita l'identificatore completo del dispositivo`

تعني `Impronta input build mancante; il risultato non è riutilizzabile` غياب بصمة الإدخال اللازمة للتحقق. وتشير `Il profilo è cambiato prima della build; il risultato non è riutilizzabile` و`Gli input sono cambiati durante la build; il risultato è stato scartato` إلى تغير البيانات؛ لا تستخدم النتيجة المستبعدة. أعد تحميل الملف إذا طُلب، واترك المدخلات ثابتة، ثم أعد preflight والبناء. احتفظ بالرسالة إذا استمر الخطأ.

المراجع التقنية لهذه الفقرة: `Impronta input build mancante; il risultato non è riutilizzabile`, `Il profilo è cambiato prima della build; il risultato non è riutilizzabile`, `Gli input sono cambiati durante la build; il risultato è stato scartato`

تصف `Caricamento dei farmaci e dei riferimenti AIFA…` و`Ricerca AIFA in corso per …` و`Verifica e salvataggio AIFA in corso per …` و`Ricerca AIFA completata per …` مراحل مراجعة AIFA. تتطلب `Inserisci un testo per la ricerca manuale AIFA` إدخال استعلام. عند `Preparazione immagine fallita: …` اقرأ السبب الداخلي وصحح المصدر أو الإعدادات قبل إعادة المحاولة.

المراجع التقنية لهذه الفقرة: `Caricamento dei farmaci e dei riferimenti AIFA…`, `Ricerca AIFA in corso per …`, `Verifica e salvataggio AIFA in corso per …`, `Ricerca AIFA completata per …`, `Inserisci un testo per la ricerca manuale AIFA`, `Preparazione immagine fallita: …`

تشير `Preparazione e validazione dell'immagine USB multi-persona…` و`Lettura del filesystem e dello spazio libero del volume…` و`Ricerca dei dispositivi USB…` و`Copia USB in corso; verifica finale in attesa…` إلى مراحل نشطة؛ انتظر. صحّح `copy_strategy` إلى `portable` أو `rsync-preferred` عند `La strategia di copia USB configurata non è valida`. أكّد الوجهة المعروضة عند `Conferma esplicitamente la destinazione prima della copia`. عند `Nessun dispositivo USB idoneo trovato` وصل أو اختر وحدة متوافقة، وافحص الرقم التسلسلي والسعة عند اختلاف المكتشف. اقرأ السبب الكامل في `Ricerca USB fallita: …` و`Target USB non disponibile: …` و`Copia USB fallita: …`. تعني `Immagine pronta e validata: …` اكتمال التجميع فقط لا النسخ. افحص الوجهة المؤقتة عند `Impossibile creare il riepilogo temporaneo: …`. بعد الإلغاء قد تكون الوجهة جزئية؛ تحقق منها وأعد النسخ. تعامل مع `Formattazione USB interrotta…` كوسيط ربما تغير، وافحص الملخص قبل إعادة استخدامه.

المراجع التقنية لهذه الفقرة: `Preparazione e validazione dell'immagine USB multi-persona…`, `Lettura del filesystem e dello spazio libero del volume…`, `Ricerca dei dispositivi USB…`, `Copia USB in corso; verifica finale in attesa…`, `La strategia di copia USB configurata non è valida`, `copy_strategy`, `portable`, `rsync-preferred`, `Conferma esplicitamente la destinazione prima della copia`, `Nessun dispositivo USB idoneo trovato`, `Ricerca USB fallita: …`, `Target USB non disponibile: …`, `Copia USB fallita: …`, `Immagine pronta e validata: …`, `Impossibile creare il riepilogo temporaneo: …`, `Formattazione USB interrotta…`

تؤكد `Build completata` و`Copia completata e immagine USB validata sul volume` النتيجة المعروضة. لا تؤكد `Build annullata al punto sicuro` أو`Evento terminale inatteso` أو`Operazione interrotta senza esito` اكتمال العملية؛ افحص المخرجات والتقرير وأعد البناء عند الحاجة. تشير `Chiusura forzata; l'operazione attiva potrebbe non aver completato i propri artefatti` و`Chiusura autorizzata senza aggiornamento completo del log` إلى إغلاق غير مكتمل؛ لا تفترض اكتمال العملية أو السجل، وافحصهما عند إعادة التشغيل.

المراجع التقنية لهذه الفقرة: `Build completata`, `Copia completata e immagine USB validata sul volume`, `Build annullata al punto sicuro`, `Evento terminale inatteso`, `Operazione interrotta senza esito`, `Chiusura forzata; l'operazione attiva potrebbe non aver completato i propri artefatti`, `Chiusura autorizzata senza aggiornamento completo del log`

## حدود التغطية

هذا المرجع يغطي المجموعات الموثقة هنا ولا يحصر كل نص ممكن. قد تختلف أسباب النظام والخدمات والمحولات حسب المنصة والإصدار. لا تعلن حل المشكلة لمجرد انتهاء العملية؛ افحص المخرجات والتقرير والملفات المتوقعة. لا تشارك بيانات صحية أو مسارات شخصية أو سجلات تشخيصية.
