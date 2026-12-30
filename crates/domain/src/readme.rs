//! Recognise a language only when the README's filename names one.

/// The filename alone, with an ISO language and optional script and region.
/// Spelling is case-insensitive. The returned tag uses hyphens and BCP 47 case.
pub fn language(filename: &str) -> Option<String> {
    let lowercase = filename.to_ascii_lowercase();
    let (stem, extension) = lowercase.rsplit_once('.')?;
    if !matches!(extension, "md" | "markdown") {
        return None;
    }
    let code = stem.strip_prefix("readme")?.strip_prefix(['.', '_', '-'])?;
    let mut parts = code.split(['-', '_']);
    let primary = parts.next()?;
    if !in_table(LANGUAGES, primary) {
        return None;
    }

    let mut tag = primary.to_owned();
    let mut next = parts.next();
    if let Some(script) = next.filter(|script| in_table(SCRIPTS, script)) {
        let (first, rest) = script.split_at(1);
        tag.push('-');
        tag.push_str(&first.to_ascii_uppercase());
        tag.push_str(rest);
        next = parts.next();
    }
    if let Some(region) = next {
        if !in_table(REGIONS, region) || parts.next().is_some() {
            return None;
        }
        tag.push('-');
        tag.push_str(&region.to_ascii_uppercase());
    }
    Some(tag)
}

fn in_table(table: &str, code: &str) -> bool {
    table.split_ascii_whitespace().any(|entry| entry == code)
}

// ISO 639-1, and the codes of three letters that translations really use. Most of
// the others mean something else in the name of a README: "mac", "new", "min",
// "dev", "old". For the same reason "io" and "ts" are missing.
const LANGUAGES: &str = "
    aa ab ae af ak am an ar as av ay az ba be bg bi bm bn bo br bs ca ce ch co cr cs cu cv cy
    da de dv dz ee el en eo es et eu fa ff fi fj fo fr fy ga gd gl gn gu gv ha he hi ho hr ht
    hu hy hz ia id ie ig ii ik is it iu ja jv ka kg ki kj kk kl km kn ko kr ks ku kv kw ky la
    lb lg li ln lo lt lu lv mg mh mi mk ml mn mr ms mt my na nb nd ne ng nl nn no nr nv ny oc
    oj om or os pa pi pl ps pt qu rm rn ro ru rw sa sc sd se sg si sk sl sm sn so sq sr ss st
    su sv sw ta te tg th ti tk tl tn to tr tt tw ty ug uk ur uz ve vi vo wa wo xh yi yo za zh
    zu ara arz ast ban bar ben bho ceb ces chi ckb cmn csb cze dan deu dsb dut ell eng fas fil
    fin fra fre frr fur ger gre gsw hak haw heb hin hmn hsb hun ind ita jbo jpn kab kmr kok
    kor krc lad lat lit lzh mai may mni msa nan nap nds nld nor nso pap per pnb pol por ron
    rum rus scn sco shn slk slo slv sma sme spa srp swe szl tam tel tet tha tlh tok tur tzm
    ukr urd vec vie wuu yue zgh zho
";

// ISO 15924.
const SCRIPTS: &str = "
    adlm afak aghb ahom arab aran armi armn avst bali bamu bass batk beng berf bhks blis bopo
    brah brai bugi buhd cakm cans cari cham cher chis chrs cirt copt cpmn cprt cyrl cyrs deva
    diak dogr dsrt dupl egyd egyh egyp elba elym ethi gara geok geor glag gong gonm goth gran
    grek gujr gukh guru hanb hang hani hano hans hant hatr hebr hira hluw hmng hmnp hntl hrkt
    hung inds ital jamo java jpan jurc kali kana kawi khar khmr khoj kitl kits knda kore kpel
    krai kthi lana laoo latf latg latn leke lepc limb lina linb lisu loma lyci lydi mahj maka
    mand mani marc maya medf mend merc mero mlym modi mong moon mroo mtei mult mymr nagm nand
    narb nbat newa nkdb nkgb nkoo nshu ogam olck onao orkh orya osge osma ougr palm pauc pcun
    pelm perm phag phli phlp phlv phnx piqd plrd prti psin ranj rjng rohg roro runr samr sara
    sarb saur seal sgnw shaw shrd shui sidd sidt sind sinh sogd sogo sora soyo sund sunu sylo
    syrc syre syrj syrn tagb takr tale talu taml tang tavt tayo telu teng tfng tglg thaa thai
    tibt tirh tnsa todr tols toto tutg ugar vaii visp vith wara wcho wole xpeo xsux yezi yiii
    zanb zinh zmth zsye zsym zxxx zyyy zzzz
";

// ISO 3166-1 and the additional regions registered as BCP 47 subtags.
const REGIONS: &str = "
    001 002 003 005 009 011 013 014 015 017 018 019 021 029 030 034 035 039 053 054 057 061 142
    143 145 150 151 154 155 202 419 ac ad ae af ag ai al am ao aq ar as at au aw ax az ba bb bd
    be bf bg bh bi bj bl bm bn bo bq br bs bt bv bw by bz ca cc cd cf cg ch ci ck cl cm cn co cp
    cr cu cv cw cx cy cz de dg dj dk dm do dz ea ec ee eg eh er es et eu ez fi fj fk fm fo fr ga
    gb gd ge gf gg gh gi gl gm gn gp gq gr gs gt gu gw gy hk hm hn hr ht hu ic id ie il im in io
    iq ir is it je jm jo jp ke kg kh ki km kn kp kr kw ky kz la lb lc li lk lr ls lt lu lv ly ma
    mc md me mf mg mh mk ml mm mn mo mp mq mr ms mt mu mv mw mx my mz na nc ne nf ng ni nl no np
    nr nu nz om pa pe pf pg ph pk pl pm pn pr ps pt pw py qa re ro rs ru rw sa sb sc sd se sg sh
    si sj sk sl sm sn so sr ss st sv sx sy sz ta tc td tf tg th tj tk tl tm tn to tr tt tv tw tz
    ua ug um un us uy uz va vc ve vg vi vn vu wf ws ye yt za zm zw
";

#[cfg(test)]
mod tests {
    use super::language;

    #[test]
    fn readme_names_with_a_language() {
        for (name, tag) in [
            ("README.en.md", "en"),
            ("ReAdMe_DE.MD", "de"),
            ("README-ja.markdown", "ja"),
            ("README.zh-CN.md", "zh-CN"),
            ("README_pt_BR.md", "pt-BR"),
            ("README.zh-hANS.md", "zh-Hans"),
            ("README-SR_latn-rs.Markdown", "sr-Latn-RS"),
            ("README-es-419.md", "es-419"),
            ("README.fil.md", "fil"),
            ("README.yue.md", "yue"),
        ] {
            assert_eq!(language(name).as_deref(), Some(tag), "{name}");
        }
    }

    #[test]
    fn readme_names_without_a_language() {
        for name in [
            "",
            "README.md",
            "README.dev.md",
            "README.old.md",
            "README.mac.md",
            "README.new.md",
            "README.ts.md",
            "README.xx.md",
            "README.und.md",
            "README.en-ZZ.md",
            "README.zh-Qwer.md",
            "README-en-.md",
            "README.en_US_GB.md",
            "README..en.md",
            "README_en.txt",
            "README.en.md.bak",
            "readmeEnglish.md",
            "docs/README.en.md",
            "NOTREADME.en.md",
        ] {
            assert_eq!(language(name), None, "{name}");
        }
    }
}
