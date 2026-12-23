//! Stato e verifica della conferma per la formattazione USB Linux.

/// Richiede checkbox e corrispondenza esatta dell'identificatore del disco.
pub fn authorized(acknowledged: bool, typed: &str, expected: &str) -> bool {
    acknowledged && !expected.is_empty() && typed == expected
}

/// Consuma sempre la conferma, anche quando il controllo fallisce.
pub fn consume_confirmation(acknowledged: &mut bool, typed: &mut String, expected: &str) -> bool {
    let result = authorized(*acknowledged, typed, expected);
    *acknowledged = false;
    typed.clear();
    result
}

#[cfg(test)]
mod tests {
    use super::authorized;

    #[test]
    fn destructive_confirmation_requires_checkbox_and_exact_identifier() {
        assert!(!authorized(false, "/dev/sdb", "/dev/sdb"));
        assert!(!authorized(true, "/dev/sd", "/dev/sdb"));
        assert!(!authorized(true, "/dev/sdb ", "/dev/sdb"));
        assert!(authorized(true, "/dev/sdb", "/dev/sdb"));
    }

    #[test]
    fn confirmation_is_consumed_and_cannot_authorize_a_second_attempt() {
        let mut acknowledged = true;
        let mut typed = "/dev/sdb".to_owned();
        assert!(super::consume_confirmation(
            &mut acknowledged,
            &mut typed,
            "/dev/sdb"
        ));
        assert!(!acknowledged);
        assert!(typed.is_empty());
        assert!(!super::consume_confirmation(
            &mut acknowledged,
            &mut typed,
            "/dev/sdb"
        ));
    }
}
