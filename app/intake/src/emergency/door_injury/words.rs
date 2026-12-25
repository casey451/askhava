//! The word lists of the garage door injury entry (INT-002, D-7643), folded: lower case, no accents,
//! no apostrophes ("my son's" is "sons"). English and Spanish stand together, since a message mixes them.

/// The room a garage door belongs to, with the usual slips of the thumb.
#[rustfmt::skip]
pub(crate) const ROOMS: &[&str] = &[
    "garage", "garages", "garge", "garag", "gargae", "grage", "garrage", "garadge", "gararge", "garaje",
    "garajes", "cochera", "cocheras", "overhead",
];
/// Room and door typed as one word.
pub(crate) const ONE_WORD: &[&str] = &["garagedoor", "garagedoors", "gargedoor", "garagdoor"];
/// The door, or the part that names it wherever it stands in the message.
#[rustfmt::skip]
pub(crate) const DOORS: &[&str] = &[
    "door", "doors", "dor", "puerta", "puertas", "porton", "portones", "opener", "openers", "spring",
    "springs", "resorte", "resortes",
];
/// Parts that name the door only right beside the room ("garage cable", "cable de la cochera").
#[rustfmt::skip]
pub(crate) const PARTS: &[&str] = &[
    "cable", "cables", "track", "tracks", "panel", "panels", "paneles", "roller", "rollers", "hinge",
    "hinges", "motor", "chain", "rail", "rails", "cadena", "riel", "rieles", "rodillo", "bisagra",
];
/// What makes a door another door ("bedroom door", "puerta del cuarto").
#[rustfmt::skip]
pub(crate) const OTHER_DOORS: &[&str] = &[
    "back", "front", "car", "truck", "van", "bedroom", "bathroom", "kitchen", "closet", "shower", "screen",
    "house", "patio", "cabinet", "oven", "fridge", "refrigerator", "sliding", "entry", "side", "carro",
    "coche", "camioneta", "troca", "casa", "cuarto", "bano", "cocina", "recamara", "refrigerador", "trasera",
];
/// People and pets beside the `FAMILY` of the SAFE reply. One with an "s" more is a plural or an owner.
#[rustfmt::skip]
pub(crate) const LIVING: &[&str] = &[
    "someone", "somebody", "person", "people", "toddler", "infant", "boy", "girl", "guy", "man", "woman",
    "lady", "grandson", "granddaughter", "grandkid", "grandchild", "grandchildren", "uncle", "aunt", "cousin",
    "nephew", "niece", "stepson", "stepdaughter", "friend", "girlfriend", "boyfriend", "fiance", "roommate",
    "neighbor", "tenant", "worker", "employee", "coworker", "customer", "guest", "dog", "doggy", "cat", "puppy",
    "pup", "kitten", "kitty", "pet", "bunny", "rabbit", "tortoise", "alguien", "persona", "personas",
    "muchacho", "muchacha", "abuelita", "abuelito", "tio", "tia", "primo", "prima", "sobrino", "sobrina",
    "suegro", "suegra", "novio", "novia", "amigo", "amiga", "vecino", "vecina", "senor", "senora",
    "trabajador", "perro", "perra", "perrito", "perrita", "gato", "gata", "gatito", "gatita", "mascota",
    "cachorro",
];
/// Pronouns a door can hurt.
#[rustfmt::skip]
pub(crate) const OBJECTS: &[&str] = &["me", "him", "us", "ella", "ellos", "ellas", "nosotros", "nosotras", "myself", "himself", "herself"];
/// A living being when nothing owned follows: "hit her" but not "hit her car", "sobre mí", "encima de él".
pub(crate) const OWNER_OR_BEING: &[&str] = &["her", "mi", "el"];
/// Pronouns that can be the hurt one before the harm ("she is stuck under the garage door").
#[rustfmt::skip]
pub(crate) const SUBJECTS: &[&str] = &["i", "he", "she", "we", "they", "them", "her", "yo", "el"];
/// The same with their verb inside: "I'm", "he's", "estoy".
#[rustfmt::skip]
pub(crate) const SUBJECTS_ARE: &[&str] = &[
    "im", "hes", "shes", "theyre", "estoy", "estamos", "quede", "quedamos",
];
/// Parts of a body.
#[rustfmt::skip]
pub(crate) const BODY: &[&str] = &[
    "leg", "legs", "arm", "arms", "hand", "hands", "finger", "fingers", "fingertip", "fingertips", "thumb",
    "thumbs", "foot", "feet", "toe", "toes", "head", "face", "neck", "shoulder", "shoulders", "knee", "knees",
    "ankle", "ankles", "wrist", "wrists", "elbow", "elbows", "back", "chest", "nose", "eye", "eyes", "ear",
    "mouth", "lip", "teeth", "tooth", "chin", "forehead", "hip", "rib", "ribs", "shin", "heel", "knuckles",
    "hair", "tail", "paw", "paws", "pierna", "piernas", "brazo", "brazos", "mano", "manos", "dedo", "dedos",
    "pie", "pies", "cabeza", "cara", "espalda", "cuello", "hombro", "rodilla", "tobillo", "muneca", "codo",
    "nariz", "ojo", "boca", "frente", "costilla", "costillas", "pecho", "cola", "jaw", "throat", "stomach", "thigh", "skull", "spine", "pata", "patita",
];
/// Parts of a body that are never also a part of a door, so "the finger" counts and "the arm" does not.
pub(crate) const FINGERS: &[&str] = &["finger", "fingers", "thumb", "thumbs", "toe", "toes"];
/// Words that own what follows them.
#[rustfmt::skip]
pub(crate) const OWNERS: &[&str] = &["my", "our", "his", "her", "their", "your", "mi", "mis", "su", "sus"];
/// Small words before a being or a part of a body.
#[rustfmt::skip]
pub(crate) const DETERMINERS: &[&str] = &[
    "the", "a", "an", "one", "of", "this", "la", "el", "los", "las", "un", "una", "my", "our", "his", "her",
    "their", "your", "mi", "mis", "su", "sus", "nuestro", "nuestra",
];
/// Adjectives there.
#[rustfmt::skip]
pub(crate) const ADJECTIVES: &[&str] = &[
    "left", "right", "little", "old", "older", "young", "younger", "poor", "whole", "big", "small", "middle",
    "index", "ring", "pinky", "lower", "upper", "elderly", "year", "yr", "years", "month", "two", "three",
    "both", "other", "bare", "pobre", "entire", "damn", "freaking",
];
/// Things that make the being before them their owner ("my husband's truck", "dog house"), and things
/// a door falls on.
#[rustfmt::skip]
pub(crate) const THINGS: &[&str] = &[
    "car", "cars", "truck", "trucks", "van", "suv", "vehicle", "bike", "bikes", "motorcycle", "scooter", "jeep",
    "trailer", "boat", "rv", "cart", "golf", "tesla", "bumper", "hood", "windshield", "tire", "mower", "wall",
    "fence", "house", "home", "crate", "kennel", "door", "doors", "gate", "bed", "food", "bowl", "stroller",
    "seat", "toy", "toys", "shelf", "freezer", "fridge", "side", "yard", "light", "lights", "crank", "lamp",
    "room", "porch", "patio", "window", "work", "tools", "tool", "stuff", "carro", "carros", "camioneta",
    "camionetas", "troca", "trocas", "coche", "coches", "auto", "autos", "camion", "moto", "bici", "bicicleta",
    "remolque", "lancha", "bote", "pared", "barda", "cofre", "parabrisas", "lado", "casa", "techo", "piso",
    "stool", "locker", "rail", "rails", "bag", "board", "pump", "brake", "cajas", "herramienta", "herramientas", "material",
];
/// Words that go on after a being, so the being was the end of it ("fell on her we need help").
#[rustfmt::skip]
pub(crate) const GOES_ON: &[&str] = &[
    "in", "on", "at", "and", "when", "while", "as", "so", "but", "or", "because", "bc", "cuz", "she", "he", "hes",
    "shes", "they", "theyre", "we", "i", "im", "it", "its", "is", "are", "was", "were", "has", "have", "had", "who",
    "bad", "badly", "hard", "really", "pretty", "very", "too", "again", "today", "yesterday", "tonight", "just",
    "now", "help", "please", "pls", "with", "from", "by", "after", "before", "last", "this", "the", "a",
    "need", "needs", "cant", "wont", "can", "there", "what", "our", "my", "out", "down", "over", "under", "twice",
    "then", "earlier", "both", "send", "call", "got", "not", "to", "y", "cuando", "ayer", "hoy", "ayuda",
    "ayudenme", "no", "esta", "estan", "estoy", "por", "necesito", "pero", "en", "con", "urgente", "ahora", "hace",
    "ya", "se", "me", "le", "la", "el", "mientras", "que", "porque", "tengo", "fuerte", "anoche", "duro", "feo", "since",
];
/// Words between the being and its harm that say nothing.
#[rustfmt::skip]
pub(crate) const LINKS: &[&str] = &[
    "s", "still", "just", "badly", "really", "seriously", "very", "all", "now", "also", "who", "has", "have", "had",
    "been", "may", "might", "maybe", "keeps", "cant", "wont", "stop", "completely", "totally", "se", "muy", "que",
    "ha", "sido", "todavia", "aun", "mal", "bien",
];
/// Words there that say the harm was done to the being ("got hurt"), not by it ("smashed the door").
#[rustfmt::skip]
pub(crate) const IS_DONE: &[&str] = &[
    "is", "are", "am", "m", "re", "was", "were", "got", "been", "be", "being", "esta", "estan", "estaba", "fue",
    "fueron", "quedo", "quedaron", "sigue", "siguen", "salio", "resulto", "sido",
];
/// Harm a being is in. Nobody says it of a door by mistake.
#[rustfmt::skip]
pub(crate) const HURT: &[&str] = &[
    "hurt", "injured", "trapped", "pinned", "bleeding", "unconscious", "killed", "atrapado", "atrapada",
    "atrapados", "atrapadas", "herido", "herida", "heridos", "lastimado", "lastimada", "lastimados", "lesionado",
    "lesionada", "sangrando", "inconsciente",
];
/// Harm that a being is in only when it was done to it: "my wife smashed the garage door" is a repair.
#[rustfmt::skip]
pub(crate) const CRUSHED: &[&str] = &[
    "crushed", "smashed", "squished", "squashed", "mashed", "aplastado", "aplastada", "aplastados", "prensado",
    "prensada", "machucado", "machucada", "golpeado", "golpeada",
];
/// Blows, read as harm only when the door gave them or a part of the body took them.
#[rustfmt::skip]
pub(crate) const STRUCK: &[&str] = &["hit", "struck", "knocked", "cut", "pinched", "scraped", "caught", "run"];
/// Harm of a part of a body.
#[rustfmt::skip]
pub(crate) const BROKEN: &[&str] = &[
    "broken", "cut", "pinched", "jammed", "severed", "bruised", "fractured", "mangled", "swollen", "quebrado",
    "quebrada", "roto", "rota", "cortado", "cortada", "fracturado", "fracturada", "hinchado", "hinchada",
];
/// Held fast, read as harm only under, in or between the door.
#[rustfmt::skip]
pub(crate) const HELD: &[&str] = &[
    "stuck", "caught", "wedged", "jammed", "atorado", "atorada", "atorados", "atascado", "atascada", "atoro",
    "atore", "trabado", "trabada",
];
/// Under the door, harm by itself ("my dog is under the garage door").
#[rustfmt::skip]
pub(crate) const UNDER: &[&str] = &["under", "underneath", "beneath", "below", "debajo", "bajo", "abajo"];
/// The other places where a door holds someone.
#[rustfmt::skip]
pub(crate) const BETWEEN: &[&str] = &["between", "behind", "against", "in", "inside", "entre", "en"];
/// Words between the place and the door.
#[rustfmt::skip]
pub(crate) const BEFORE_DOOR: &[&str] = &[
    "the", "my", "our", "a", "this", "that", "your", "his", "her", "their", "heavy", "closed", "broken", "big",
    "fallen", "old", "bottom", "of", "metal", "de", "del", "la", "el", "mi", "un", "una", "los", "su",
];
/// What a door does next: "stuck in the garage door won't open" is stuck in the garage.
#[rustfmt::skip]
pub(crate) const DOOR_DOES: &[&str] = &[
    "wont", "will", "is", "isnt", "doesnt", "does", "cant", "not", "has", "needs", "broke", "stuck", "no", "se",
    "esta", "would", "wouldnt", "stopped",
];
/// Verbs whose object is hurt, whole beings and parts of a body alike.
#[rustfmt::skip]
pub(crate) const HARMS: &[&str] = &[
    "hit", "struck", "smashed", "crushed", "hurt", "injured", "trapped", "pinned", "knocked", "squished",
    "squashed", "flattened", "mashed", "smacked", "whacked", "whipped", "slammed", "bumped", "clipped", "pinched", "scraped",
    "killed", "crushing", "pinning", "squishing",
];
/// Verbs that hurt only a part of a body: "broke my finger", never "my son broke the garage door".
#[rustfmt::skip]
pub(crate) const HARMS_BODY: &[&str] = &[
    "broke", "cut", "snapped", "caught", "got", "took", "tore", "ripped", "severed", "sliced", "gashed",
    "fractured", "jammed", "banged", "busted", "bruised", "sprained", "dislocated", "split", "lost", "bit",
    "chopped", "stabbed", "poked", "closed", "shut", "landed", "lastime", "machuque", "corte", "golpee", "quebre",
    "rompi", "atore",
];
/// Words after "hit me" that make it a request, and the money it asks for.
pub(crate) const HIT_ME: &[&str] = &["up", "back", "asap", "off"];
#[rustfmt::skip]
pub(crate) const MONEY: &[&str] = &[
    "price", "prices", "pricing", "quote", "quotes", "estimate", "estimates", "bid", "bill", "bills", "cost",
    "number", "numbers", "offer", "deal", "info", "details", "message", "text", "fee", "fees", "charge", "invoice", "contract",
];
/// What a door does before it lands on someone.
#[rustfmt::skip]
pub(crate) const FALLS: &[&str] = &[
    "fell", "fel", "fall", "falling", "fallen", "came", "dropped", "drop", "landed", "closed", "shut", "slammed", "crashed",
    "smashed", "collapsed", "rolled", "tipped", "swung", "ran", "lowered", "cayo", "callo", "cayeron", "cerro", "bajo",
    "desplomo", "vino",
];
/// Words between the fall and "on", beside the door's own name.
#[rustfmt::skip]
pub(crate) const FALL_WORDS: &[&str] = &[
    "down", "right", "back", "off", "straight", "hard", "directly", "suddenly", "shut", "closed", "crashing",
    "crashed", "slamming", "out", "fast", "the", "my", "our", "it", "its", "la", "el", "una", "un", "los", "de",
    "del", "mi", "toda", "still", "now", "ceiling", "techo",
];
/// On someone.
#[rustfmt::skip]
pub(crate) const ON: &[&str] = &[
    "on", "onto", "into", "upon", "over", "against", "sobre", "encima", "arriba", "en", "a", "al",
];
/// Spanish verbs whose object is hurt.
#[rustfmt::skip]
pub(crate) const HARMS_ES: &[&str] = &[
    "aplasto", "golpeo", "lastimo", "atrapo", "machuco", "pego", "prenso", "hirio", "lesiono", "pellizco", "tumbo",
    "apachurro", "apreto", "aplastaron", "golpearon", "pegaron", "lastimaron", "aplastando", "prensando",
    "lastimando",
];
/// Spanish verbs that hurt only a part of a body ("me rompió la puerta" is a repair).
#[rustfmt::skip]
pub(crate) const HARMS_BODY_ES: &[&str] = &[
    "corto", "quebro", "rompio", "fracturo", "agarro", "atoro", "arranco", "abrio", "mocho", "trabo", "dio",
];
/// The Spanish falls that hurt with only a "me" or "le" before them ("le cayó"), misspelled too.
pub(crate) const FALLS_ES: &[&str] = &["cayo", "callo", "cayeron"];
/// Harm the speaker did to herself: "me lastimé".
#[rustfmt::skip]
pub(crate) const HURT_MYSELF: &[&str] = &[
    "lastime", "machuque", "golpee", "pellizque", "heri", "lesione", "aplaste", "prense", "corte", "pegue",
];
/// The one hurt, before the Spanish verb.
#[rustfmt::skip]
pub(crate) const CLITICS: &[&str] = &["me", "nos", "le", "les", "lo", "la", "los", "las", "se"];
/// Words that take the harm back wherever they stand before it.
#[rustfmt::skip]
pub(crate) const DENIES: &[&str] = &[
    "not", "didnt", "didn", "doesnt", "dont", "never", "none", "neither", "nor", "without", "wasnt", "werent",
    "isnt", "arent", "almost", "nearly", "nunca", "ni",
    "sin", "casi", "nobody", "ningun", "ninguna",
];
/// Before "someone", these make the harm a worry ("before someone is hurt").
pub(crate) const WORRIES: &[&str] = &["if", "before", "until", "case", "unless", "antes", "si"];
/// Words that make a verb a wish, a fear or a request ("could hit someone", "can you hit me").
#[rustfmt::skip]
pub(crate) const HEDGES: &[&str] = &[
    "could", "couldve", "can", "cant", "might", "may", "will", "itll", "ll", "would", "wouldve", "wouldnt", "wont",
    "should", "shouldnt", "couldnt", "to", "gonna", "please", "lets", "puede", "podria", "va",
];
/// Words a denial or a hedge reaches over ("didn't the garage door", "no se me").
#[rustfmt::skip]
pub(crate) const REACHED_OVER: &[&str] = &[
    "it", "have", "has", "be", "get", "got", "been", "just", "even", "ever", "actually", "the", "my", "our", "of",
    "did", "one", "any", "someone", "somebody", "you", "me", "nos", "le", "les", "lo", "la", "los", "las", "se",
    "el", "mi", "mis", "de", "del", "that", "que",
];
/// "Caused the door to fall on my leg": here "to" is no wish.
pub(crate) const CAUSED: &[&str] = &["caused", "causing", "causes", "made"];
/// "Could the garage door fall on someone?" asks, and nobody is hurt yet.
pub(crate) const ASKS: &[&str] = &["could", "can", "will", "would", "might", "may"];
/// Spanish "me cayó bien": he made a good impression.
pub(crate) const NOT_A_FALL: &[&str] = &["bien", "mal", "gordo", "gorda", "susto"];
/// Calls for help before a report with no subject ("help stuck under the garage door").
#[rustfmt::skip]
pub(crate) const HELP: &[&str] = &["help", "please", "hi", "hello", "hey", "emergency", "ayuda", "because", "urgent"];

/// He or she, and "ella está": one other person, who may wait behind the door.
pub(crate) const SHE: &[&str] = &["he", "she", "hes", "shes", "el", "ella"];
/// Kept in the garage, harm only when the door won't open.
#[rustfmt::skip]
pub(crate) const LOCKED: &[&str] = &[
    "stuck", "locked", "atorado", "atorada", "atorados", "atoradas", "encerrado", "encerrada", "encerrados",
    "encerradas",
];
/// In the garage.
pub(crate) const INSIDE: &[&str] = &["in", "inside", "en", "adentro", "dentro"];
/// A door, or a hand, that does not do what follows.
#[rustfmt::skip]
pub(crate) const CANT: &[&str] = &[
    "wont", "cant", "cannot", "couldnt", "doesnt", "wouldnt", "didnt", "isnt", "not", "unable", "no",
];
/// What a shut door does not do.
#[rustfmt::skip]
pub(crate) const OPENS: &[&str] = &[
    "open", "opens", "opening", "budge", "raise", "lift", "up", "abre", "abren", "abria", "abrio", "abrir",
    "abrirla", "abrirse", "sube", "subir",
];
/// A door, or its spring, that is shut for good.
#[rustfmt::skip]
pub(crate) const JAMMED: &[&str] = &[
    "jammed", "stuck", "atorada", "atorado", "trabada", "trabado", "atascada", "atascado",
    "broken", "broke", "rota", "roto", "rompio", "quebro", "quebrada", "quebrado", "descompuesta", "descompuso",
];
/// What a broken door does not do.
pub(crate) const WORKS: &[&str] = &[
    "work",
    "working",
    "works",
    "funciona",
    "funcionando",
    "sirve",
];
/// Bursting, harm only in someone's face.
pub(crate) const BURSTS: &[&str] = &["exploded", "popped", "flew"];
pub(crate) const FACE: &[&str] = &["face", "eye", "eyes"];

/// Every list above, so a test can check that no street name was written into one (TD-INT-40).
#[cfg(test)]
#[rustfmt::skip]
pub(crate) const ALL: &[&[&str]] = &[
    ROOMS, ONE_WORD, DOORS, PARTS, OTHER_DOORS, LIVING, OBJECTS, OWNER_OR_BEING, SUBJECTS, SUBJECTS_ARE, BODY,
    FINGERS, OWNERS, DETERMINERS, ADJECTIVES, THINGS, GOES_ON, LINKS, IS_DONE, HURT, CRUSHED, STRUCK, BROKEN,
    HELD, UNDER, BETWEEN, BEFORE_DOOR, DOOR_DOES, HARMS, HARMS_BODY, HIT_ME, MONEY, FALLS, FALL_WORDS, ON,
    HARMS_ES, HARMS_BODY_ES, FALLS_ES, HURT_MYSELF, CLITICS, DENIES, WORRIES, HEDGES, REACHED_OVER, CAUSED, ASKS, NOT_A_FALL, HELP,
    SHE, LOCKED, INSIDE, CANT, OPENS, JAMMED, WORKS, BURSTS, FACE,
];
