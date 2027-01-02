//! The word lists of the 911-list matcher (INT-002, INT-037), kept apart from the matching code
//! in `emergency.rs`. Every list is folded text: lower case, no accents.
//! Requirements: INT-002, INT-037.

/// The gas words, with the Spanish spelling slip "gaz".
pub(super) const GAS_WORDS: &[&str] = &["gas", "gaz", "propane", "propano"];
/// The signs a gas word needs, English and Spanish stems, anywhere in the message ("huelo gas en
/// la cocina", "hay una fuga en la tuberia de gas"; "el medidor de gas silba").
pub(super) const GAS_SIGNS: &[&str] = &[
    "leak", "hiss", "whistl", "smell", "odor", "odour", "stink", "fume", "huel", "olor", "fuga",
    "escap", "silb", "sise", "chifl", "guel", "uel",
];
pub(super) const GAS_PHRASES: &[&str] = &[
    "rotten egg",
    "sulfur",
    "sulphur",
    "fuga de gas",
    "escape de gas",
    "huele a gas",
    "olor a gas",
    "sale gas",
    "huevo podrido",
];
/// Gas phrases read as whole words only, so "echando gasolina a la podadora" names no gas leak.
pub(super) const GAS_PHRASES_WHOLE: &[&str] = &[
    "tira gas",
    "tirando gas",
    "botando gas",
    "echando gas",
    "saliendo gas",
    "saliendo el gas",
];
pub(super) const ALARM_WORDS: &[&str] = &["alarm", "detector", "alarma"];
pub(super) const GOING_OFF: &[&str] = &[
    "going off",
    "goes off",
    "went off",
    "sounding",
    "ringing",
    "wont stop",
    "suena",
    "sonando",
];
pub(super) const CHIRP_WORDS: &[&str] = &["chirp"];
pub(super) const BEEP_WORDS: &[&str] = &["beep", "pita", "pitando"];
/// INT-037: only complete clues clear a beep. "Lower floor" gives a location.
pub(super) const BATTERY_CLUES: &[&str] = &[
    "battery",
    "batterys", // Folded drops the apostrophe in "battery's dead".
    "batteries",
    "bateria",
    "baterias",
    "low",
    "every minute",
    "once a minute",
    "cada minuto",
];
/// Phrases that never count as smoke or fire by themselves (INT-002): the detectors and alarms,
/// the fire features INT-002 names, a fire extinguisher, fire ants, "no smoking" and smoked food.
/// A bare "smoked" ("the dryer smoked") still counts.
pub(super) const NOT_SMOKE: &[&str] = &[
    "smoke detector",
    "smoke detectors",
    "smoke alarm",
    "smoke alarms",
    "detector de humo",
    "detector de humos",
    "detectores de humo",
    "detectores de humos",
    "alarma de humo",
    "alarma de humos",
    "alarmas de humo",
    "alarmas de humos",
    "fire alarm",
    "fire alarms",
    "fire pit",
    "fire pits",
    "fire table",
    "fire tables",
    "fire sprinkler",
    "fire sprinklers",
    "fire extinguisher",
    "fire extinguishers",
    "fire ant",
    "fire ants",
    "non smoking",
    "no smoking",
    "smoked brisket",
    "smoked a brisket",
    "smoked some brisket",
    "smoked ribs",
    "smoked some ribs",
    "smoked a turkey",
    "smoked turkey",
    "smoked pork",
    "smoked a pork",
    "smoked meat",
    "smoked meats",
    "smoked some meat",
    "smoked a ham",
    "smoked salmon",
    "smoked sausage",
    "smoked fish",
];
/// Words beginning with a smoke stem that name no smoke.
pub(super) const NOT_SMOKE_WORDS: &[&str] = &["smoker", "smokers", "smokeless", "nonsmoker"];
pub(super) const FIRE_PHRASES: &[&str] = &["en llamas"];
/// The everyday Spanish fire word, read only after a [`LUMBRE_LEADS`] word.
pub(super) const LUMBRE: &str = "lumbre";
/// "Lumbre", a fire only after one of these words ("hay lumbre en la cocina"): alone it is also a
/// stove flame.
pub(super) const LUMBRE_LEADS: &[&str] = &["hay", "agarro", "con"];
/// The word before "hay lumbre" that makes it no fire ("no hay lumbre", the stove won't light).
pub(super) const NOT_LUMBRE_HAY: &str = "no";
/// The stem of a "cocinar" word before "con lumbre" that makes it cooking ("cocino con lumbre").
pub(super) const COOK_STEM_ES: &str = "cocin";
/// The kitchen, a noun, not a "cocinar" word, after a [`PLACE_ARTICLES_ES`] word ("mi cocina con
/// lumbre").
pub(super) const KITCHEN_ES: &str = "cocina";
/// The words before a burning word in a Spanish place fire ("se quema mi cocina").
pub(super) const BURN_LEADS_ES: &[&str] = &["se", "me", "esta"];
/// The Spanish catching-fire word read as a [`BURN_STEM_ES`] word there ("se prendio la casa").
pub(super) const CAUGHT_FIRE_ES: &str = "prendio";
/// The words between that burning word and a [`BURNING_PLACES_ES`] place.
pub(super) const PLACE_ARTICLES_ES: &[&str] =
    &["la", "el", "mi", "su", "nuestra", "nuestro", "un", "una"];
pub(super) const FIRE_STEMS: &[&str] = &["smok", "flame", "humo", "fuego", "incendi"];
/// Something burning with no electric part named, a smoke or fire report: these phrases,
/// or a burning word beside a smell word ("burning smell", "burnt toast smell": any burning smell
/// errs toward 911), never "se quema el foco" or "the bulb burned out", which name no smell.
pub(super) const BURNING_PHRASES: &[&str] = &[
    "something is burning",
    "something burning",
    "somethings burning",
    "se esta quemando",
    "se estan quemando",
    "algo se quema",
    "se quema algo",
    "se quema la casa",
    "se quema mi casa",
    "se quema la cocina",
];
/// Spanish burnt words, kept whole for the street-name check.
pub(super) const BURNT_ES: &[&str] = &["quemado", "quemada", "quemados", "quemadas"];
/// The Spanish burning stem read beside a smell word, any form ("huele a quemado", "quemándose",
/// "se quemó y hay olor"); with no smell word "se quemó el motor" stays clear.
pub(super) const BURN_STEM_ES: &[&str] = &["quem"];
/// Words with the burning stem that name no fire, a stove burner or a burn on the skin.
pub(super) const NOT_BURNT_ES: &[&str] = &["quemador", "quemadores", "quemadura", "quemaduras"];
/// Places that, burning, are a fire however it is said ("my house is burning"); never a
/// bulb, a hand or toast, so "the bulb burned out" and "the toast burned" stay clear. Each is also
/// read with an "s" after it, the folded possessive ("the kitchen's burning").
pub(super) const BURNING_PLACES: &[&str] = &[
    "house",
    "home",
    "garage",
    "kitchen",
    "roof",
    "attic",
    "wall",
    "yard",
    "shed",
    "trailer",
    "building",
    "apartment",
    "room",
];
/// Spanish places that, before "se" and a `quem` word, are a fire ("mi casa se quema");
/// never a bulb, a fuse or a motor, so "el foco se quemó" stays clear.
pub(super) const BURNING_PLACES_ES: &[&str] = &[
    "casa",
    "cocina",
    "garaje",
    "cochera",
    "techo",
    "cuarto",
    "recamara",
    "habitacion",
    "sala",
    "pared",
    "atico",
    "edificio",
    "apartamento",
    "departamento",
    "traila",
];
/// The linking words allowed between a place and "burning" ("the garage is burning").
pub(super) const BURNING_LINKS: &[&str] = &["is", "are", "s"];
/// Smell stems a burning word needs to name a burning smell.
pub(super) const SMELL_STEMS: &[&str] = &["smell", "odor", "odour", "stink", "huel", "olor"];
pub(super) const ELECTRIC_PARTS: &[&str] = &[
    "outlet",
    "plug",
    "cord",
    "switch",
    "breaker",
    "panel",
    "enchufe",
    "toma",
    "cable",
    "interruptor",
];
/// Words beginning with the part "toma" that name no outlet: the verb "tomar" and "tomate".
/// Every other form still counts as one ("tomas", "tomada", "tomacorriente").
pub(super) const NOT_OUTLET_STEMS: &[&str] =
    &["tomar", "tomat", "tomam", "toman", "tomab", "tomast"];
/// The same as whole words: "tomada" is an outlet, "tomado" is not.
pub(super) const NOT_OUTLET: &[&str] = &["tomado", "tomados"];
/// "Corriente", also misspelled: inside or after a "tomar" word it makes the word an outlet
/// ("tomarcorriente", "la tomar de corriente").
pub(super) const CURRENT_STEMS: &[&str] = &["corri", "corie"];
/// Words before a "tomar" word that make it a noun, a misspelled "toma" ("la toman").
pub(super) const ARTICLES_ES: &[&str] =
    &["la", "las", "el", "los", "una", "un", "mi", "esta", "esa"];
/// Phrases that are not an electrical hazard however they are described: a spark plug,
/// "sparkling" as clean or new, and the verb "toma". "My outlet is sparkling" may mean
/// sparking, so it still matches.
pub(super) const NOT_ELECTRIC: &[&str] = &[
    "spark plug",
    "spark plugs",
    "sparkling clean",
    "sparkling new",
    "cuanto toma",
    "cuanto tiempo toma",
];
pub(super) const ELECTRIC_STEMS: &[&str] = &["spark", "smok", "chispa", "quema"];
/// Stove burners, which hold the stem "quema" and name no burning; "quemadura" is not
/// here, since a scorch mark beside a part is a hazard.
pub(super) const BURNERS_ES: &[&str] = &["quemador", "quemadores"];
/// Burning as a whole word, so a stove "burner" is not burning.
pub(super) const BURNING: &[&str] = &["burn", "burns", "burning", "burned", "burnt"];
/// Alarms that are never a CO or smoke alarm going off, in either language. "Alarma de
/// seguridad" is not here: it also means a safety alarm.
pub(super) const NOT_HOME_ALARM: &[&str] = &[
    "car alarm",
    "car alarms",
    "burglar alarm",
    "burglar alarms",
    "security alarm",
    "security alarms",
    "alarm clock",
    "alarm clocks",
    "alarma del carro",
    "alarma de carro",
    "alarma de mi carro",
    "alarma de un carro",
    "alarma del coche",
    "alarma de coche",
    "alarma de mi coche",
    "alarma de un coche",
    "alarma del auto",
    "alarma de auto",
    "alarma de mi auto",
    "alarma de la camioneta",
    "alarma de mi camioneta",
    "alarma de la troca",
    "alarma de mi troca",
    "alarmas de carros",
    "alarmas de coches",
    "alarma antirrobo",
    "alarma de robo",
    "alarma contra robo",
    "alarma contra robos",
    "alarma del despertador",
];
/// Carbon monoxide named beside a [`NOT_HOME_ALARM`] alarm: a security alarm can sense it, so then
/// no alarm is left out. Read anywhere in a word, so a slip of the space bar still counts.
pub(super) const CO_PARTS: &[&str] = &["monox", "arbon"];
/// The same as whole words ("C.O." folds to "c o"). "Co" is also a company's or a co-op's; that errs
/// toward 911.
pub(super) const CO_WORDS: &[&str] = &["co", "co2", "c o", "c0", "c02"];
pub(super) const POWER_LINE: &[&str] = &[
    "power line down",
    "power lines down",
    "line down",
    "lines down",
    "line is down",
    "lines are down",
    "line fell",
    "lines fell",
    "line came down",
    "lines came down",
    "line fallen",
    "wire down",
    "wires down",
    "wire fell",
    "wires fell",
    "downed power line",
    "downed line",
    "downed wire",
    "fallen power line",
    "fallen line",
    "power line sparking",
    "power lines sparking",
    "sparking power line",
    "sparking line",
    "sparking wire",
    "wire sparking",
    "wires sparking",
    "wire is sparking",
    "wires are sparking",
    "line is sparking",
    "lines are sparking",
    "cable caido",
];
/// Lines that are not power lines: removed before the power-line phrases.
pub(crate) const NOT_POWER_LINE: &[&str] = &[
    "phone line",
    "phone lines",
    "telephone line",
    "telephone lines",
    "internet line",
    "internet lines",
    "fiber line",
    "fiber lines",
    "phone wire",
    "phone wires",
];
/// Street suffixes whose name before them is removed before matching.
pub(crate) const STREET_SUFFIXES: &[&str] = &[
    "ave", "avenue", "st", "street", "ln", "lane", "rd", "road", "dr", "drive", "blvd", "ct",
    "court", "pl", "cir", "circle", "trl", "trail", "pkwy", "hwy", "loop",
];
/// At most this many name words are removed before a street suffix.
pub(super) const MAX_STREET_WORDS: usize = 3;
/// Words never taken as part of a street name, whatever their case: small joining words (English
/// and Spanish), so "gas leak at house on main st" keeps its hazard. Never a
/// street name of any market (national-ready: market values come from data).
pub(super) const NOT_STREET_WORDS: &[&str] = &[
    "on", "at", "by", "near", "in", "of", "the", "from", "to", "off", "and", "a", "an", "is",
    "are", "my", "our", "your", "her", "his", "their", "this", "that", "it", "its", "i", "we",
    "there", "here", "with", "for", "next", "behind", "over", "under", "outside", "inside", "en",
    "de", "del", "la", "las", "el", "los", "y", "con", "por", "cerca", "mi", "un", "una",
];
/// More words never taken as part of a street name: they say where a hazard is or ask for help, so
/// "400 smoke everywhere main st" keeps its hazard.
pub(super) const NOT_STREET_CALLS: &[&str] = &["everywhere", "now", "help", "ayuda"];
/// Hazard stems beside the matcher's own lists (`HAZARD_LISTS`) that a street name without a
/// house number never takes: fire, a loud, sounding or ringing alarm, llamas, caído, a line or
/// wire.
pub(super) const HAZARD_STEMS: &[&str] = &[
    "fire", "loud", "sound", "ring", "llama", "caid", "line", "wire",
];
/// The endings a hazard stem may carry and still be a hazard word ("whistl" + "ing", "chispa" +
/// "s", "quema" + "ndo"), typed fast too ("smokin'", "smokn", "flamez"); any other ending is
/// a street name ("smoketree").
pub(super) const HAZARD_ENDINGS: &[&str] = &[
    "", "s", "es", "e", "ed", "d", "t", "ing", "y", "ey", "ly", "a", "o", "as", "os", "do", "da",
    "ndo", "ido", "in", "n", "en", "eing", "ng", "ig", "ings", "z", "ez",
];
/// The only 911-list stems a street name after a house number may hold:
/// "Smoke Tree", "Smoky Hill", "Flame Tree". Never "fire", whose word is the 911 list's own.
pub(super) const STREET_NAME_STEMS: &[&str] = &["smok", "flame"];
/// The endings a [`STREET_NAME_STEMS`] stem takes in a street name: bare or an adjective
/// ("smoke", "smoky", "smokey"), never a plural or verb ending.
pub(super) const STREET_NAME_ENDINGS: &[&str] = &["", "e", "y", "ey"];
/// The stems of a hazard word.
pub(super) const HAZARD_LISTS: &[&[&str]] = &[
    GAS_WORDS,
    GAS_SIGNS,
    ALARM_WORDS,
    BEEP_WORDS,
    FIRE_STEMS,
    ELECTRIC_PARTS,
    ELECTRIC_STEMS,
    BURNING,
    BURNT_ES,
    HAZARD_STEMS,
];
#[cfg(test)]
/// Every word list of the matcher, so a test can check that no street name was written into one
/// (TD-INT-40).
pub(crate) const WORD_LISTS: &[&[&str]] = &[
    GAS_WORDS,
    GAS_SIGNS,
    GAS_PHRASES,
    GAS_PHRASES_WHOLE,
    ALARM_WORDS,
    GOING_OFF,
    CHIRP_WORDS,
    BEEP_WORDS,
    BATTERY_CLUES,
    NOT_SMOKE,
    NOT_SMOKE_WORDS,
    FIRE_PHRASES,
    LUMBRE_LEADS,
    BURN_LEADS_ES,
    PLACE_ARTICLES_ES,
    FIRE_STEMS,
    BURNING_PHRASES,
    BURNT_ES,
    BURN_STEM_ES,
    NOT_BURNT_ES,
    BURNING_PLACES,
    BURNING_PLACES_ES,
    BURNING_LINKS,
    SMELL_STEMS,
    ELECTRIC_PARTS,
    NOT_OUTLET_STEMS,
    NOT_OUTLET,
    CURRENT_STEMS,
    ARTICLES_ES,
    NOT_ELECTRIC,
    ELECTRIC_STEMS,
    BURNERS_ES,
    BURNING,
    NOT_HOME_ALARM,
    CO_PARTS,
    CO_WORDS,
    POWER_LINE,
    NOT_POWER_LINE,
    STREET_SUFFIXES,
    NOT_STREET_WORDS,
    HAZARD_STEMS,
    HAZARD_ENDINGS,
    STREET_NAME_STEMS,
    STREET_NAME_ENDINGS,
];
