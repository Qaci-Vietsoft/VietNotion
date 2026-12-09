mod email;
mod names;

pub(crate) use email::find_email;
pub(crate) use names::{
    find_names, is_given_name, is_middle_name, is_plain_space_between, is_surname, tokenize_words,
    WordToken,
};
