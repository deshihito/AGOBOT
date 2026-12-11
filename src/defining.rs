// project import `config` resolved via crate::

pub fn format_log(message: String) -> String {
    let mut now = config.get_now().strftime("%Y-%m-%d %H:%M:%S");
    format!("[{}] {}", now, message)
}

fn main() {}
