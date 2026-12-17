fn main() {
    if let Err(err) = licencify::main() {
        let code = licencify::report_error(&err);
        std::process::exit(code);
    }
}
