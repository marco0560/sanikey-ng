//! Primitive validation helpers shared by configuration parsers.

mod localization;
mod paths;
mod tables;
mod values;

pub(super) use localization::{
    static_message as localized_message, template as localized_template,
};
pub(super) use paths::{expand_user_path, resolve_path};
pub(super) use tables::{
    error, error_with_localized_message, error_with_template, reject_unknown, require_table,
    required_string, table_or_empty,
};
pub(super) use values::{
    optional_bool, optional_choice, optional_color, optional_float, optional_nullable_string,
    optional_positive_integer, optional_short_string, optional_string, optional_string_list,
};
