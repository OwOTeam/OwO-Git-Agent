//! Directories describe everything in English. What people most often look for
//! is translated by this small list, and the page says so. No model is asked.

/// English, Chinese and German. A word that English has as well, such as
/// `Browser` or `Test`, is not here.
const WORDS: [(&str, &[&str], &[&str]); 80] = [
    ("database", &["数据库"], &["datenbank", "datenbanken"]),
    ("browser", &["浏览器"], &[]),
    ("search", &["搜索", "检索"], &["suche", "suchen"]),
    (
        "web search",
        &["网页搜索", "联网搜索"],
        &["websuche", "internetsuche"],
    ),
    ("weather", &["天气"], &["wetter"]),
    ("map", &["地图"], &["karte", "karten", "landkarte"]),
    ("calendar", &["日历", "日程"], &["kalender", "termine"]),
    (
        "mail",
        &["邮件", "邮箱", "电子邮件"],
        &["e-mail", "e-mails"],
    ),
    ("chat", &["聊天"], &[]),
    ("message", &["消息", "短信"], &["nachricht", "nachrichten"]),
    ("file", &["文件"], &["datei", "dateien"]),
    ("filesystem", &["文件系统"], &["dateisystem"]),
    ("document", &["文档"], &["dokument", "dokumente"]),
    (
        "documentation",
        &["说明文档", "技术文档"],
        &["dokumentation"],
    ),
    (
        "spreadsheet",
        &["表格", "电子表格"],
        &["tabelle", "tabellen"],
    ),
    (
        "slides",
        &["幻灯片", "演示文稿"],
        &["folien", "präsentation"],
    ),
    ("image", &["图片", "图像"], &["bild", "bilder"]),
    ("photo", &["照片"], &["foto", "fotos"]),
    ("video", &["视频"], &[]),
    ("audio", &["音频"], &[]),
    ("music", &["音乐"], &["musik"]),
    ("speech", &["语音"], &["spracherkennung"]),
    ("translation", &["翻译"], &["übersetzung", "übersetzen"]),
    ("news", &["新闻"], &[]),
    ("finance", &["金融", "财务"], &["finanzen"]),
    ("stock", &["股票"], &["aktie", "aktien"]),
    (
        "payment",
        &["支付", "付款"],
        &["zahlung", "zahlungen", "bezahlen"],
    ),
    ("invoice", &["发票"], &["rechnung", "rechnungen"]),
    ("shop", &["商店", "电商"], &["onlineshop"]),
    ("travel", &["旅行", "旅游"], &["reise", "reisen"]),
    ("flight", &["航班", "机票"], &["flug", "flüge"]),
    ("hotel", &["酒店"], &["unterkunft"]),
    ("notes", &["笔记"], &["notiz", "notizen"]),
    ("task", &["任务"], &["aufgabe", "aufgaben"]),
    ("todo", &["待办"], &["todo-liste"]),
    (
        "project",
        &["项目", "项目管理"],
        &["projekt", "projekte", "projektmanagement"],
    ),
    ("issue", &["议题", "工单"], &[]),
    (
        "knowledge",
        &["知识", "知识库"],
        &["wissen", "wissensdatenbank"],
    ),
    ("memory", &["记忆"], &["gedächtnis", "erinnerung"]),
    ("graph", &["图谱", "知识图谱"], &["graphen"]),
    ("chart", &["图表"], &["diagramm", "diagramme"]),
    ("diagram", &["流程图", "示意图"], &["schaubild"]),
    ("design", &["设计"], &["entwurf", "gestaltung"]),
    ("security", &["安全"], &["sicherheit"]),
    ("password", &["密码"], &["passwort", "passwörter"]),
    ("monitoring", &["监控"], &["überwachung"]),
    ("logs", &["日志"], &["protokoll", "protokolle"]),
    ("error", &["错误", "报错"], &["fehler"]),
    ("test", &["测试"], &["testen"]),
    ("code", &["代码"], &["quellcode"]),
    ("deploy", &["部署"], &["bereitstellung", "bereitstellen"]),
    ("cloud", &["云", "云服务"], &[]),
    ("container", &["容器"], &[]),
    ("network", &["网络"], &["netzwerk"]),
    ("server", &["服务器"], &[]),
    ("storage", &["存储"], &["speicher"]),
    ("backup", &["备份"], &["sicherung"]),
    ("terminal", &["终端"], &["konsole"]),
    ("shell", &["命令行"], &["befehlszeile", "kommandozeile"]),
    ("crawler", &["爬虫", "抓取"], &["auslesen"]),
    ("website", &["网站", "网页"], &["webseite", "webseiten"]),
    (
        "analytics",
        &["统计", "数据分析"],
        &["statistik", "auswertung"],
    ),
    ("data", &["数据"], &["daten"]),
    ("customer", &["客户"], &["kunde", "kunden"]),
    ("marketing", &["营销"], &["werbung"]),
    ("game", &["游戏"], &["spiel", "spiele"]),
    ("phone", &["手机", "电话"], &["telefon"]),
    ("smart home", &["智能家居"], &["hausautomation"]),
    ("time", &["时间", "时区"], &["zeit", "uhrzeit", "zeitzone"]),
    ("math", &["数学", "计算"], &["mathematik", "rechnen"]),
    ("science", &["科学"], &["wissenschaft"]),
    ("paper", &["论文"], &["studie", "studien"]),
    ("book", &["图书", "书籍"], &["buch", "bücher"]),
    ("health", &["健康"], &["gesundheit"]),
    ("law", &["法律"], &["recht", "gesetz", "gesetze"]),
    ("education", &["教育", "学习"], &["bildung", "lernen"]),
    ("recipe", &["菜谱", "食谱"], &["rezept", "rezepte"]),
    ("sport", &["体育", "运动"], &[]),
    ("social", &["社交", "社交媒体"], &["soziale medien"]),
    ("automation", &["自动化"], &["automatisierung"]),
];

/// The English word for what somebody typed, or `None` if it stays as it is.
/// In Chinese, the longest known word inside counts, as in `查数据库`.
pub fn in_english(typed: &str) -> Option<&'static str> {
    let typed = typed.trim().to_lowercase();
    let german = |words: &[&str]| words.contains(&typed.as_str());
    if let Some((english, ..)) = WORDS.iter().find(|(_, _, words)| german(words)) {
        return Some(english);
    }
    let inside = WORDS.iter().flat_map(|(english, words, _)| {
        let fits = words.iter().filter(|word| typed.contains(**word));
        fits.map(move |word| (word.chars().count(), *english))
    });
    // Of several words with the same length, the first one in the list.
    inside
        .fold(None, |best: Option<(usize, &str)>, found| match best {
            Some(best) if best.0 >= found.0 => Some(best),
            _ => Some(found),
        })
        .map(|(_, english)| english)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_what_people_look_for() {
        assert_eq!(in_english("数据库"), Some("database"));
        assert_eq!(in_english(" 查数据库 "), Some("database"));
        assert_eq!(in_english("联网搜索"), Some("web search"));
        assert_eq!(in_english("Datenbank"), Some("database"));
        assert_eq!(in_english("Präsentation"), Some("slides"));
        for stays in [
            "postgres",
            "browser",
            "github",
            "量子",
            "",
            "Datenbankserver",
        ] {
            assert_eq!(in_english(stays), None, "{stays}");
        }
    }

    #[test]
    fn says_each_word_only_once() {
        let mut seen = std::collections::HashSet::new();
        for (english, chinese, german) in WORDS {
            assert!(english.is_ascii() && english.len() >= 3, "{english}");
            for word in chinese.iter().chain(german) {
                assert!(seen.insert(*word), "{word} is there twice");
                assert_eq!(*word, word.to_lowercase(), "{word}");
            }
        }
    }

    #[test]
    fn leaves_english_words_alone() {
        for (english, _, german) in WORDS {
            assert!(!german.contains(&english), "{english}");
        }
    }
}
