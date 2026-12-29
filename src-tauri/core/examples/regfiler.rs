//! Checks the `regfiler` folder and explains the result in Swedish for the owner. Prints Markdown.
use astral_core::{regfiles::{with_files, FILES}, tweaks::{Catalogue, EMBEDDED}};

fn main() {
    let base = Catalogue::parse(EMBEDDED).expect("tweaks.json is valid");
    let name = |id: &str| base.find(id).map_or(id.to_string(), |t| t.title.clone());
    let quoted = |e: &str| e.split('"').skip(1).step_by(2).map(str::to_string).collect::<Vec<_>>();
    let swedish = |e: &str| {
        let q = quoted(e);
        if let Some(rest) = e.strip_prefix("Duplicate target ") {
            return format!("`{}` finns redan i Astral, i rutan \"{}\". Ta bort den raden ur filen.", rest.split(": used by").next().unwrap_or(rest), name(&q[0]));
        }
        if e.starts_with("Duplicate title") || e.starts_with("Duplicate id") {
            return "Det finns redan en ruta med det namnet. Döp om filen.".to_string();
        }
        if e.contains(" twice") {
            return format!("Samma värde står två gånger i filen: {}", e.split_once("changes ").map_or(e, |x| x.1));
        }
        match e.split_once(" is not allowed: ") {
            Some((what, why)) => format!("`{}` är inte tillåtet ({}).", what.split_once(": ").map_or(what, |x| x.1), why.trim_end_matches('.')),
            None => e.to_string(),
        }
    };
    println!("## Dina regfiler\n");
    if FILES.is_empty() {
        println!("Mappen är tom.");
    }
    let mut bad = 0;
    for (i, (file, bytes)) in FILES.iter().enumerate() {
        // Together with the files before it, so that two of them cannot do the same thing.
        let good: Vec<_> = FILES[..i].iter().copied().filter(|f| with_files(EMBEDDED, &[*f]).and_then(|t| Catalogue::parse(&t)).is_ok()).chain([(*file, *bytes)]).collect();
        match with_files(EMBEDDED, &good).and_then(|t| Catalogue::parse(&t)) {
            Ok(c) => println!("- ✅ **{file}** blir rutan \"{}\" ({})", c.tweaks.last().unwrap().title, c.tweaks.last().unwrap().sub),
            Err(e) => {
                bad += 1;
                println!("- ❌ **{file}** kan inte läggas in:");
                for x in e {
                    println!("  - {}", swedish(x.strip_prefix(&format!("regfiler/{file}: ")).unwrap_or(&x)));
                }
            }
        }
    }
    if bad > 0 {
        println!("\nRätta filen, ta bort den, eller skicka den till Claude. Ingen ny version släpps förrän alla är gröna.");
        std::process::exit(1);
    }
}
