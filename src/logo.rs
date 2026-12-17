use crate::ModuleConfig;
use crate::color::ColorResolver;

pub fn print_logo(config: &ModuleConfig, resolver: &ColorResolver) {
    let color = resolver.get_color("primaria");
    let reset = resolver.get_color("reset");

    if let Some(text) = &config.text {
        // Turns the literal "\e" into the escape character (ASCII 27)
        let processed_text = text.replace(r"\e", "\x1b");

        print!("{}{}{}", color, processed_text, reset);

        if !processed_text.ends_with("\n") {
            println!();
        }
    }
}
