pub fn greet(name: &str) -> String {
    format!("Hello {name}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_is_in_the_greeting() {
        assert_eq!(greet("Ada"), "Hello Ada");
    }
}
