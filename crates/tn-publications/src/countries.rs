//! Countries: the numbers and letters the trade sources use, and the names people do (#595, #612).
//!
//! Numbers and letters are those of ISO 3166-1. Names are those of the Unicode Common Locale Data
//! Repository, taken from Babel 2.17 on 2027-01-01. The statistics institute and UN Comtrade use the
//! numbers, Eurostat the letters.

use tn_mcp_common::fold;

/// A country.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Country {
    /// Its number in ISO 3166-1.
    pub number: u16,
    /// Its two letters there.
    pub letters: &'static str,
    pub en: &'static str,
    pub fr: &'static str,
    pub ar: &'static str,
}

/// Numbers UN Comtrade uses in place of those of ISO, from its list of reporters of 2027-01-01.
const COMTRADE: &[(u16, u16)] = &[(250, 251), (356, 699), (578, 579), (756, 757), (840, 842)];

/// Short names that people write.
const SHORT: &[(&str, &str)] = &[
    ("usa", "US"),
    ("us", "US"),
    ("uk", "GB"),
    ("england", "GB"),
    ("angleterre", "GB"),
    ("uae", "AE"),
    ("holland", "NL"),
    ("hollande", "NL"),
    ("russie", "RU"),
    ("south korea", "KR"),
    ("turkey", "TR"),
];

impl Country {
    /// Its number at UN Comtrade.
    pub(crate) fn comtrade(self) -> u16 {
        COMTRADE
            .iter()
            .find(|(iso, _)| *iso == self.number)
            .map_or(self.number, |(_, own)| *own)
    }

    /// Its letters at Eurostat.
    pub(crate) fn eurostat(self) -> &'static str {
        match self.letters {
            "GR" => "EL",
            other => other,
        }
    }
}

/// The country with a number.
pub(crate) fn numbered(number: u16) -> Option<Country> {
    all().find(|country| country.number == number)
}

/// The country with a number at UN Comtrade.
pub(crate) fn of_comtrade(number: u16) -> Option<Country> {
    all().find(|country| country.comtrade() == number)
}

/// The country someone names in English, French or Arabic, by its two letters or by its number.
/// Otherwise the names that resemble it.
pub(crate) fn named(text: &str) -> Result<Country, Vec<&'static str>> {
    let plain = |text: &str| -> String {
        let folded = fold(text);
        let words = folded.split(|c: char| !c.is_alphanumeric());
        words
            .filter(|word| !word.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    };
    let asked = plain(text);
    if let Ok(number) = asked.parse::<u16>() {
        return numbered(number).ok_or_else(Vec::new);
    }
    let short = SHORT.iter().find(|(name, _)| *name == asked);
    let letters = short.map_or_else(
        || text.trim().to_uppercase(),
        |(_, letters)| (*letters).to_owned(),
    );
    if let Some(country) = all().find(|country| country.letters == letters) {
        return Ok(country);
    }
    let names = |country: &Country| [country.en, country.fr, country.ar].map(plain);
    if let Some(country) = all().find(|country| names(country).contains(&asked)) {
        return Ok(country);
    }
    let like: Vec<Country> = all()
        .filter(|country| {
            asked.chars().count() > 3
                && names(country)
                    .iter()
                    .any(|name| name.contains(&asked) || asked.contains(name.as_str()))
        })
        .collect();
    match like.as_slice() {
        [country] => Ok(*country),
        several => Err(several.iter().map(|country| country.en).collect()),
    }
}

fn all() -> impl Iterator<Item = Country> {
    COUNTRIES
        .iter()
        .map(|(number, letters, en, fr, ar)| Country {
            number: *number,
            letters,
            en,
            fr,
            ar,
        })
}

type Row = (u16, &'static str, &'static str, &'static str, &'static str);

const COUNTRIES: &[Row] = &[
    (4, "AF", "Afghanistan", "Afghanistan", "أفغانستان"),
    (8, "AL", "Albania", "Albanie", "ألبانيا"),
    (10, "AQ", "Antarctica", "Antarctique", "أنتاركتيكا"),
    (12, "DZ", "Algeria", "Algérie", "الجزائر"),
    (
        16,
        "AS",
        "American Samoa",
        "Samoa américaines",
        "ساموا الأمريكية",
    ),
    (20, "AD", "Andorra", "Andorre", "أندورا"),
    (24, "AO", "Angola", "Angola", "أنغولا"),
    (
        28,
        "AG",
        "Antigua & Barbuda",
        "Antigua-et-Barbuda",
        "أنتيغوا وبربودا",
    ),
    (31, "AZ", "Azerbaijan", "Azerbaïdjan", "أذربيجان"),
    (32, "AR", "Argentina", "Argentine", "الأرجنتين"),
    (36, "AU", "Australia", "Australie", "أستراليا"),
    (40, "AT", "Austria", "Autriche", "النمسا"),
    (44, "BS", "Bahamas", "Bahamas", "جزر البهاما"),
    (48, "BH", "Bahrain", "Bahreïn", "البحرين"),
    (50, "BD", "Bangladesh", "Bangladesh", "بنغلاديش"),
    (51, "AM", "Armenia", "Arménie", "أرمينيا"),
    (52, "BB", "Barbados", "Barbade", "بربادوس"),
    (56, "BE", "Belgium", "Belgique", "بلجيكا"),
    (60, "BM", "Bermuda", "Bermudes", "برمودا"),
    (64, "BT", "Bhutan", "Bhoutan", "بوتان"),
    (68, "BO", "Bolivia", "Bolivie", "بوليفيا"),
    (
        70,
        "BA",
        "Bosnia & Herzegovina",
        "Bosnie-Herzégovine",
        "البوسنة والهرسك",
    ),
    (72, "BW", "Botswana", "Botswana", "بوتسوانا"),
    (74, "BV", "Bouvet Island", "Île Bouvet", "جزيرة بوفيه"),
    (76, "BR", "Brazil", "Brésil", "البرازيل"),
    (84, "BZ", "Belize", "Belize", "بليز"),
    (
        86,
        "IO",
        "British Indian Ocean Territory",
        "Territoire britannique de l’océan Indien",
        "الإقليم البريطاني في المحيط الهندي",
    ),
    (90, "SB", "Solomon Islands", "Îles Salomon", "جزر سليمان"),
    (
        92,
        "VG",
        "British Virgin Islands",
        "Îles Vierges britanniques",
        "جزر فيرجن البريطانية",
    ),
    (96, "BN", "Brunei", "Brunei", "بروناي"),
    (100, "BG", "Bulgaria", "Bulgarie", "بلغاريا"),
    (
        104,
        "MM",
        "Myanmar (Burma)",
        "Myanmar (Birmanie)",
        "ميانمار (بورما)",
    ),
    (108, "BI", "Burundi", "Burundi", "بوروندي"),
    (112, "BY", "Belarus", "Biélorussie", "بيلاروس"),
    (116, "KH", "Cambodia", "Cambodge", "كمبوديا"),
    (120, "CM", "Cameroon", "Cameroun", "الكاميرون"),
    (124, "CA", "Canada", "Canada", "كندا"),
    (132, "CV", "Cape Verde", "Cap-Vert", "الرأس الأخضر"),
    (136, "KY", "Cayman Islands", "Îles Caïmans", "جزر كايمان"),
    (
        140,
        "CF",
        "Central African Republic",
        "République centrafricaine",
        "جمهورية أفريقيا الوسطى",
    ),
    (144, "LK", "Sri Lanka", "Sri Lanka", "سريلانكا"),
    (148, "TD", "Chad", "Tchad", "تشاد"),
    (152, "CL", "Chile", "Chili", "تشيلي"),
    (156, "CN", "China", "Chine", "الصين"),
    (158, "TW", "Taiwan", "Taïwan", "تايوان"),
    (
        162,
        "CX",
        "Christmas Island",
        "Île Christmas",
        "جزيرة كريسماس",
    ),
    (
        166,
        "CC",
        "Cocos (Keeling) Islands",
        "Îles Cocos",
        "جزر كوكوس (كيلينغ)",
    ),
    (170, "CO", "Colombia", "Colombie", "كولومبيا"),
    (174, "KM", "Comoros", "Comores", "جزر القمر"),
    (175, "YT", "Mayotte", "Mayotte", "مايوت"),
    (
        178,
        "CG",
        "Congo - Brazzaville",
        "Congo-Brazzaville",
        "الكونغو - برازافيل",
    ),
    (
        180,
        "CD",
        "Congo - Kinshasa",
        "Congo-Kinshasa",
        "الكونغو - كينشاسا",
    ),
    (184, "CK", "Cook Islands", "Îles Cook", "جزر كوك"),
    (188, "CR", "Costa Rica", "Costa Rica", "كوستاريكا"),
    (191, "HR", "Croatia", "Croatie", "كرواتيا"),
    (192, "CU", "Cuba", "Cuba", "كوبا"),
    (196, "CY", "Cyprus", "Chypre", "قبرص"),
    (203, "CZ", "Czechia", "Tchéquie", "التشيك"),
    (204, "BJ", "Benin", "Bénin", "بنين"),
    (208, "DK", "Denmark", "Danemark", "الدانمرك"),
    (212, "DM", "Dominica", "Dominique", "دومينيكا"),
    (
        214,
        "DO",
        "Dominican Republic",
        "République dominicaine",
        "جمهورية الدومينيكان",
    ),
    (218, "EC", "Ecuador", "Équateur", "الإكوادور"),
    (222, "SV", "El Salvador", "Salvador", "السلفادور"),
    (
        226,
        "GQ",
        "Equatorial Guinea",
        "Guinée équatoriale",
        "غينيا الاستوائية",
    ),
    (231, "ET", "Ethiopia", "Éthiopie", "إثيوبيا"),
    (232, "ER", "Eritrea", "Érythrée", "إريتريا"),
    (233, "EE", "Estonia", "Estonie", "إستونيا"),
    (234, "FO", "Faroe Islands", "Îles Féroé", "جزر فارو"),
    (
        238,
        "FK",
        "Falkland Islands",
        "Îles Malouines",
        "جزر فوكلاند",
    ),
    (
        239,
        "GS",
        "South Georgia & South Sandwich Islands",
        "Géorgie du Sud-et-les Îles Sandwich du Sud",
        "جورجيا الجنوبية وجزر ساندويتش الجنوبية",
    ),
    (242, "FJ", "Fiji", "Fidji", "فيجي"),
    (246, "FI", "Finland", "Finlande", "فنلندا"),
    (248, "AX", "Åland Islands", "Îles Åland", "جزر آلاند"),
    (250, "FR", "France", "France", "فرنسا"),
    (
        254,
        "GF",
        "French Guiana",
        "Guyane française",
        "غويانا الفرنسية",
    ),
    (
        258,
        "PF",
        "French Polynesia",
        "Polynésie française",
        "بولينيزيا الفرنسية",
    ),
    (
        260,
        "TF",
        "French Southern Territories",
        "Terres australes françaises",
        "الأقاليم الجنوبية الفرنسية",
    ),
    (262, "DJ", "Djibouti", "Djibouti", "جيبوتي"),
    (266, "GA", "Gabon", "Gabon", "الغابون"),
    (268, "GE", "Georgia", "Géorgie", "جورجيا"),
    (270, "GM", "Gambia", "Gambie", "غامبيا"),
    (
        275,
        "PS",
        "Palestinian Territories",
        "Territoires palestiniens",
        "الأراضي الفلسطينية",
    ),
    (276, "DE", "Germany", "Allemagne", "ألمانيا"),
    (288, "GH", "Ghana", "Ghana", "غانا"),
    (292, "GI", "Gibraltar", "Gibraltar", "جبل طارق"),
    (296, "KI", "Kiribati", "Kiribati", "كيريباتي"),
    (300, "GR", "Greece", "Grèce", "اليونان"),
    (304, "GL", "Greenland", "Groenland", "غرينلاند"),
    (308, "GD", "Grenada", "Grenade", "غرينادا"),
    (312, "GP", "Guadeloupe", "Guadeloupe", "غوادلوب"),
    (316, "GU", "Guam", "Guam", "غوام"),
    (320, "GT", "Guatemala", "Guatemala", "غواتيمالا"),
    (324, "GN", "Guinea", "Guinée", "غينيا"),
    (328, "GY", "Guyana", "Guyana", "غيانا"),
    (332, "HT", "Haiti", "Haïti", "هايتي"),
    (
        334,
        "HM",
        "Heard & McDonald Islands",
        "Îles Heard-et-MacDonald",
        "جزيرة هيرد وجزر ماكدونالد",
    ),
    (
        336,
        "VA",
        "Vatican City",
        "État de la Cité du Vatican",
        "الفاتيكان",
    ),
    (340, "HN", "Honduras", "Honduras", "هندوراس"),
    (
        344,
        "HK",
        "Hong Kong SAR China",
        "R.A.S. chinoise de Hong Kong",
        "هونغ كونغ الصينية (منطقة إدارية خاصة)",
    ),
    (348, "HU", "Hungary", "Hongrie", "هنغاريا"),
    (352, "IS", "Iceland", "Islande", "آيسلندا"),
    (356, "IN", "India", "Inde", "الهند"),
    (360, "ID", "Indonesia", "Indonésie", "إندونيسيا"),
    (364, "IR", "Iran", "Iran", "إيران"),
    (368, "IQ", "Iraq", "Irak", "العراق"),
    (372, "IE", "Ireland", "Irlande", "أيرلندا"),
    (376, "IL", "Israel", "Israël", "إسرائيل"),
    (380, "IT", "Italy", "Italie", "إيطاليا"),
    (384, "CI", "Côte d’Ivoire", "Côte d’Ivoire", "ساحل العاج"),
    (388, "JM", "Jamaica", "Jamaïque", "جامايكا"),
    (392, "JP", "Japan", "Japon", "اليابان"),
    (398, "KZ", "Kazakhstan", "Kazakhstan", "كازاخستان"),
    (400, "JO", "Jordan", "Jordanie", "الأردن"),
    (404, "KE", "Kenya", "Kenya", "كينيا"),
    (408, "KP", "North Korea", "Corée du Nord", "كوريا الشمالية"),
    (410, "KR", "South Korea", "Corée du Sud", "كوريا الجنوبية"),
    (414, "KW", "Kuwait", "Koweït", "الكويت"),
    (417, "KG", "Kyrgyzstan", "Kirghizstan", "قيرغيزستان"),
    (418, "LA", "Laos", "Laos", "لاوس"),
    (422, "LB", "Lebanon", "Liban", "لبنان"),
    (426, "LS", "Lesotho", "Lesotho", "ليسوتو"),
    (428, "LV", "Latvia", "Lettonie", "لاتفيا"),
    (430, "LR", "Liberia", "Liberia", "ليبيريا"),
    (434, "LY", "Libya", "Libye", "ليبيا"),
    (438, "LI", "Liechtenstein", "Liechtenstein", "ليختنشتاين"),
    (440, "LT", "Lithuania", "Lituanie", "ليتوانيا"),
    (442, "LU", "Luxembourg", "Luxembourg", "لوكسمبورغ"),
    (
        446,
        "MO",
        "Macao SAR China",
        "R.A.S. chinoise de Macao",
        "منطقة ماكاو الإدارية الخاصة",
    ),
    (450, "MG", "Madagascar", "Madagascar", "مدغشقر"),
    (454, "MW", "Malawi", "Malawi", "ملاوي"),
    (458, "MY", "Malaysia", "Malaisie", "ماليزيا"),
    (462, "MV", "Maldives", "Maldives", "جزر المالديف"),
    (466, "ML", "Mali", "Mali", "مالي"),
    (470, "MT", "Malta", "Malte", "مالطا"),
    (474, "MQ", "Martinique", "Martinique", "جزر المارتينيك"),
    (478, "MR", "Mauritania", "Mauritanie", "موريتانيا"),
    (480, "MU", "Mauritius", "Maurice", "موريشيوس"),
    (484, "MX", "Mexico", "Mexique", "المكسيك"),
    (492, "MC", "Monaco", "Monaco", "موناكو"),
    (496, "MN", "Mongolia", "Mongolie", "منغوليا"),
    (498, "MD", "Moldova", "Moldavie", "مولدوفا"),
    (499, "ME", "Montenegro", "Monténégro", "الجبل الأسود"),
    (500, "MS", "Montserrat", "Montserrat", "مونتسرات"),
    (504, "MA", "Morocco", "Maroc", "المغرب"),
    (508, "MZ", "Mozambique", "Mozambique", "موزمبيق"),
    (512, "OM", "Oman", "Oman", "عُمان"),
    (516, "NA", "Namibia", "Namibie", "ناميبيا"),
    (520, "NR", "Nauru", "Nauru", "ناورو"),
    (524, "NP", "Nepal", "Népal", "نيبال"),
    (528, "NL", "Netherlands", "Pays-Bas", "هولندا"),
    (531, "CW", "Curaçao", "Curaçao", "كوراساو"),
    (533, "AW", "Aruba", "Aruba", "أروبا"),
    (
        534,
        "SX",
        "Sint Maarten",
        "Saint-Martin (partie néerlandaise)",
        "سانت مارتن",
    ),
    (
        535,
        "BQ",
        "Caribbean Netherlands",
        "Pays-Bas caribéens",
        "هولندا الكاريبية",
    ),
    (
        540,
        "NC",
        "New Caledonia",
        "Nouvelle-Calédonie",
        "كاليدونيا الجديدة",
    ),
    (548, "VU", "Vanuatu", "Vanuatu", "فانواتو"),
    (554, "NZ", "New Zealand", "Nouvelle-Zélande", "نيوزيلندا"),
    (558, "NI", "Nicaragua", "Nicaragua", "نيكاراغوا"),
    (562, "NE", "Niger", "Niger", "النيجر"),
    (566, "NG", "Nigeria", "Nigeria", "نيجيريا"),
    (570, "NU", "Niue", "Niue", "نيوي"),
    (574, "NF", "Norfolk Island", "Île Norfolk", "جزيرة نورفولك"),
    (578, "NO", "Norway", "Norvège", "النرويج"),
    (
        580,
        "MP",
        "Northern Mariana Islands",
        "Îles Mariannes du Nord",
        "جزر ماريانا الشمالية",
    ),
    (
        581,
        "UM",
        "U.S. Outlying Islands",
        "Îles mineures éloignées des États-Unis",
        "جزر الولايات المتحدة النائية",
    ),
    (583, "FM", "Micronesia", "Micronésie", "ميكرونيزيا"),
    (584, "MH", "Marshall Islands", "Îles Marshall", "جزر مارشال"),
    (585, "PW", "Palau", "Palaos", "بالاو"),
    (586, "PK", "Pakistan", "Pakistan", "باكستان"),
    (591, "PA", "Panama", "Panama", "بنما"),
    (
        598,
        "PG",
        "Papua New Guinea",
        "Papouasie-Nouvelle-Guinée",
        "بابوا غينيا الجديدة",
    ),
    (600, "PY", "Paraguay", "Paraguay", "باراغواي"),
    (604, "PE", "Peru", "Pérou", "بيرو"),
    (608, "PH", "Philippines", "Philippines", "الفلبين"),
    (
        612,
        "PN",
        "Pitcairn Islands",
        "Îles Pitcairn",
        "جزر بيتكيرن",
    ),
    (616, "PL", "Poland", "Pologne", "بولندا"),
    (620, "PT", "Portugal", "Portugal", "البرتغال"),
    (624, "GW", "Guinea-Bissau", "Guinée-Bissau", "غينيا بيساو"),
    (626, "TL", "Timor-Leste", "Timor oriental", "تيمور - ليشتي"),
    (630, "PR", "Puerto Rico", "Porto Rico", "بورتوريكو"),
    (634, "QA", "Qatar", "Qatar", "قطر"),
    (638, "RE", "Réunion", "La Réunion", "روينيون"),
    (642, "RO", "Romania", "Roumanie", "رومانيا"),
    (643, "RU", "Russia", "Russie", "روسيا"),
    (646, "RW", "Rwanda", "Rwanda", "رواندا"),
    (
        652,
        "BL",
        "St. Barthélemy",
        "Saint-Barthélemy",
        "سان بارتليمي",
    ),
    (654, "SH", "St. Helena", "Sainte-Hélène", "سانت هيلينا"),
    (
        659,
        "KN",
        "St. Kitts & Nevis",
        "Saint-Christophe-et-Niévès",
        "سانت كيتس ونيفيس",
    ),
    (660, "AI", "Anguilla", "Anguilla", "أنغويلا"),
    (662, "LC", "St. Lucia", "Sainte-Lucie", "سانت لوسيا"),
    (663, "MF", "St. Martin", "Saint-Martin", "سان مارتن"),
    (
        666,
        "PM",
        "St. Pierre & Miquelon",
        "Saint-Pierre-et-Miquelon",
        "سان بيير ومكويلون",
    ),
    (
        670,
        "VC",
        "St. Vincent & Grenadines",
        "Saint-Vincent-et-les Grenadines",
        "سانت فنسنت وجزر غرينادين",
    ),
    (674, "SM", "San Marino", "Saint-Marin", "سان مارينو"),
    (
        678,
        "ST",
        "São Tomé & Príncipe",
        "Sao Tomé-et-Principe",
        "ساو تومي وبرينسيبي",
    ),
    (
        682,
        "SA",
        "Saudi Arabia",
        "Arabie saoudite",
        "المملكة العربية السعودية",
    ),
    (686, "SN", "Senegal", "Sénégal", "السنغال"),
    (688, "RS", "Serbia", "Serbie", "صربيا"),
    (690, "SC", "Seychelles", "Seychelles", "سيشل"),
    (694, "SL", "Sierra Leone", "Sierra Leone", "سيراليون"),
    (702, "SG", "Singapore", "Singapour", "سنغافورة"),
    (703, "SK", "Slovakia", "Slovaquie", "سلوفاكيا"),
    (704, "VN", "Vietnam", "Viêt Nam", "فيتنام"),
    (705, "SI", "Slovenia", "Slovénie", "سلوفينيا"),
    (706, "SO", "Somalia", "Somalie", "الصومال"),
    (710, "ZA", "South Africa", "Afrique du Sud", "جنوب أفريقيا"),
    (716, "ZW", "Zimbabwe", "Zimbabwe", "زيمبابوي"),
    (724, "ES", "Spain", "Espagne", "إسبانيا"),
    (728, "SS", "South Sudan", "Soudan du Sud", "جنوب السودان"),
    (729, "SD", "Sudan", "Soudan", "السودان"),
    (
        732,
        "EH",
        "Western Sahara",
        "Sahara occidental",
        "الصحراء الغربية",
    ),
    (740, "SR", "Suriname", "Suriname", "سورينام"),
    (
        744,
        "SJ",
        "Svalbard & Jan Mayen",
        "Svalbard et Jan Mayen",
        "سفالبارد وجان ماين",
    ),
    (748, "SZ", "Eswatini", "Eswatini", "إسواتيني"),
    (752, "SE", "Sweden", "Suède", "السويد"),
    (756, "CH", "Switzerland", "Suisse", "سويسرا"),
    (760, "SY", "Syria", "Syrie", "سوريا"),
    (762, "TJ", "Tajikistan", "Tadjikistan", "طاجيكستان"),
    (764, "TH", "Thailand", "Thaïlande", "تايلاند"),
    (768, "TG", "Togo", "Togo", "توغو"),
    (772, "TK", "Tokelau", "Tokelau", "توكيلاو"),
    (776, "TO", "Tonga", "Tonga", "تونغا"),
    (
        780,
        "TT",
        "Trinidad & Tobago",
        "Trinité-et-Tobago",
        "ترينيداد وتوباغو",
    ),
    (
        784,
        "AE",
        "United Arab Emirates",
        "Émirats arabes unis",
        "الإمارات العربية المتحدة",
    ),
    (788, "TN", "Tunisia", "Tunisie", "تونس"),
    (792, "TR", "Türkiye", "Turquie", "تركيا"),
    (795, "TM", "Turkmenistan", "Turkménistan", "تركمانستان"),
    (
        796,
        "TC",
        "Turks & Caicos Islands",
        "Îles Turques-et-Caïques",
        "جزر توركس وكايكوس",
    ),
    (798, "TV", "Tuvalu", "Tuvalu", "توفالو"),
    (800, "UG", "Uganda", "Ouganda", "أوغندا"),
    (804, "UA", "Ukraine", "Ukraine", "أوكرانيا"),
    (
        807,
        "MK",
        "North Macedonia",
        "Macédoine du Nord",
        "مقدونيا الشمالية",
    ),
    (818, "EG", "Egypt", "Égypte", "مصر"),
    (
        826,
        "GB",
        "United Kingdom",
        "Royaume-Uni",
        "المملكة المتحدة",
    ),
    (831, "GG", "Guernsey", "Guernesey", "غيرنزي"),
    (832, "JE", "Jersey", "Jersey", "جيرسي"),
    (833, "IM", "Isle of Man", "Île de Man", "جزيرة مان"),
    (834, "TZ", "Tanzania", "Tanzanie", "تنزانيا"),
    (840, "US", "United States", "États-Unis", "الولايات المتحدة"),
    (
        850,
        "VI",
        "U.S. Virgin Islands",
        "Îles Vierges des États-Unis",
        "جزر فيرجن الأمريكية",
    ),
    (854, "BF", "Burkina Faso", "Burkina Faso", "بوركينا فاسو"),
    (858, "UY", "Uruguay", "Uruguay", "أورغواي"),
    (860, "UZ", "Uzbekistan", "Ouzbékistan", "أوزبكستان"),
    (862, "VE", "Venezuela", "Venezuela", "فنزويلا"),
    (
        876,
        "WF",
        "Wallis & Futuna",
        "Wallis-et-Futuna",
        "جزر والس وفوتونا",
    ),
    (882, "WS", "Samoa", "Samoa", "ساموا"),
    (887, "YE", "Yemen", "Yémen", "اليمن"),
    (894, "ZM", "Zambia", "Zambie", "زامبيا"),
];

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::*;

    #[test]
    fn a_country_is_known_by_every_name_people_use() {
        for (text, letters) in [
            ("Spain", "ES"),
            ("espagne", "ES"),
            ("إسبانيا", "ES"),
            ("ES", "ES"),
            ("724", "ES"),
            ("USA", "US"),
            ("États-Unis", "US"),
            ("Libye", "LY"),
            ("الجزائر", "DZ"),
            ("Turkey", "TR"),
        ] {
            assert_eq!(named(text).expect(text).letters, letters, "{text}");
        }
        assert!(named("Atlantis").expect_err("none").is_empty());
        assert!(named("Guinea").expect("exact").letters == "GN");
        assert!(named("congo").expect_err("two").len() > 1);
    }

    /// France, India, Norway, Switzerland and the United States have another number there.
    #[test]
    fn five_countries_have_another_number_at_comtrade() {
        let france = named("France").expect("France");
        assert_eq!((france.number, france.comtrade()), (250, 251));
        assert_eq!(of_comtrade(842).expect("842").letters, "US");
        assert_eq!(COMTRADE.len(), 5);
        assert_eq!(named("Greece").expect("Greece").eurostat(), "EL");
    }

    #[test]
    fn no_number_stands_twice() {
        let mut numbers: Vec<u16> = all().map(|country| country.number).collect();
        numbers.dedup();
        assert_eq!(numbers.len(), COUNTRIES.len());
    }
}
