use laravel::http::Download;

const FORMULA_TRIGGERS: [char; 6] = ['=', '+', '-', '@', '\t', '\r'];

pub fn download(filename: &str, headers: &[String], rows: &[Vec<String>]) -> Download {
    Download::new(filename.to_owned(), build(headers, rows)).content_type("text/csv; charset=UTF-8")
}

pub fn build(headers: &[String], rows: &[Vec<String>]) -> String {
    let mut csv = String::from("\u{feff}");

    for row in std::iter::once(headers).chain(rows.iter().map(Vec::as_slice)) {
        let line: Vec<String> = row.iter().map(|value| enclose(&cell(value))).collect();
        csv.push_str(&line.join(","));
        csv.push('\n');
    }

    csv
}

pub fn cell(value: &str) -> String {
    match value.chars().next() {
        Some(first) if FORMULA_TRIGGERS.contains(&first) && !is_numeric(value) => format!("'{value}"),
        _ => value.to_owned(),
    }
}

fn is_numeric(value: &str) -> bool {
    value.trim().parse::<f64>().is_ok_and(f64::is_finite)
}

fn enclose(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r', '\t', ' ']) {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_owned()
    }
}
