use std::collections::HashMap;

pub fn lookup(port: u16) -> Option<&'static str> {
    static MAP: std::sync::OnceLock<HashMap<u16, &'static str>> = std::sync::OnceLock::new();
    let m = MAP.get_or_init(|| {
        let mut h = HashMap::new();
        h.insert(20, "FTP Data");
        h.insert(21, "FTP");
        h.insert(22, "SSH");
        h.insert(23, "Telnet");
        h.insert(25, "SMTP");
        h.insert(53, "DNS");
        h.insert(80, "HTTP");
        h.insert(110, "POP3");
        h.insert(143, "IMAP");
        h.insert(443, "HTTPS");
        h.insert(465, "SMTPS");
        h.insert(587, "SMTP (submission)");
        h.insert(993, "IMAPS");
        h.insert(995, "POP3S");
        h.insert(3000, "Dev server (common)");
        h.insert(3306, "MySQL");
        h.insert(5432, "PostgreSQL");
        h.insert(5672, "RabbitMQ");
        h.insert(6379, "Redis");
        h.insert(8080, "HTTP Alt");
        h.insert(8443, "HTTPS Alt");
        h.insert(9200, "Elasticsearch");
        h.insert(27017, "MongoDB");
        h
    });
    m.get(&port).copied()
}
