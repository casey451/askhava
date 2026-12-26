//! The word lists that tell a person or pet hurt or trapped now from ordinary job talk.
//! Requirements: INT-002. Decisions: D-7690.
//!
//! Every word is folded: lower case, no accents, no apostrophes ("she's" is "shes", "my son's" is
//! "my sons"). English and Spanish stand together, since one message may mix them.

/// People and pets beside the `FAMILY` of the SAFE reply. One with an "s" more is a plural or an
/// owner. No wild animal: a bird in the vent is a job.
#[rustfmt::skip]
pub(super) const LIVING: &[&str] = &[
    "someone", "somebody", "person", "people", "toddler", "infant", "boy", "girl", "guy", "man", "men",
    "woman", "women", "lady", "grandson", "granddaughter", "grandkid", "grandchild", "grandchildren", "uncle",
    "aunt", "cousin", "nephew", "niece", "stepson", "stepdaughter", "stepdad", "stepmom", "friend",
    "girlfriend", "boyfriend", "fiance", "roommate", "neighbor", "tenant", "worker", "employee", "coworker",
    "helper", "customer", "guest", "visitor", "roofer", "painter", "plumber", "electrician", "contractor",
    "handyman", "landscaper", "student", "dog", "doggy", "cat", "puppy", "puppies", "pup", "kitten", "kitty",
    "pet", "bunny", "rabbit", "tortoise", "horse", "alguien", "persona", "gente", "hombre", "mujer",
    "muchacho", "muchacha", "abuelita", "abuelito", "tio", "tia", "primo", "prima", "sobrino", "sobrina",
    "suegro", "suegra", "novio", "novia", "amigo", "amiga", "vecino", "vecina", "senor", "senora",
    "trabajador", "trabajadores", "hubby", "nana", "granny", "gramma", "kiddo", "teenager", "everyone", "everybody", "huband", "landlord", "landlady", "boss", "husbend", "daugter", "companero", "perro", "perra", "perrito", "perrita", "gato", "gata",
    "gatito", "gatita", "mascota", "cachorro", "caballo", "bebito", "bebita", "technician", "installer", "inspector", "driver", "cleaner", "carpenter", "mechanic", "welder"];
/// Pronouns that name the one in danger before the harm. "It" is not here: it is mostly a thing.
pub(super) const SUBJECTS: &[&str] = &[
    "i", "he", "she", "we", "they", "him", "her", "yo", "el", "ella", "ellos", "ellas",
];
/// The same with their verb inside, or a Spanish verb that says who.
#[rustfmt::skip]
pub(super) const SUBJECTS_ARE: &[&str] = &[
    "im", "ive", "hes", "shes", "theyre", "someones", "estoy", "estamos", "quede", "quedamos",
];
/// The speaker, whose "I'm stuck" is mostly talk ([`super::stuck`]).
pub(super) const SPEAKER: &[&str] = &[
    "i", "im", "ive", "we", "were", "yo", "estoy", "estamos", "quede", "quedamos", "they", "theyre",
];
/// Pronouns that take the harm. "Them" is not here: it is mostly things.
pub(super) const OBJECTS: &[&str] = &["me", "him", "us", "ella", "myself", "himself", "herself"];
/// Words that own what follows them.
pub(super) const OWNERS: &[&str] = &[
    "my", "our", "his", "her", "their", "your", "mi", "mis", "su", "sus", "nuestro", "nuestra",
];
/// Small words before a being, a part of a body or a place.
#[rustfmt::skip]
pub(super) const DETERMINERS: &[&str] = &[
    "the", "a", "an", "one", "this", "that", "some", "la", "el", "los", "las", "un", "una", "unos", "al",
    "del", "de", "of",
];
/// Adjectives there, with the words of an age ("3 year old").
#[rustfmt::skip]
pub(super) const ADJECTIVES: &[&str] = &[
    "left", "right", "little", "old", "older", "oldest", "young", "younger", "youngest", "poor", "whole",
    "big", "small", "middle", "index", "ring", "pinky", "lower", "upper", "elderly", "year", "yr", "years",
    "month", "months", "two", "three", "both", "other", "bare", "pobre", "entire", "back", "side", "top",
    "front", "bad", "long",
];
/// Things a being owns, so "my husband's truck" and "the dog door" name no being.
#[rustfmt::skip]
pub(super) const THINGS: &[&str] = &[
    "car", "cars", "truck", "trucks", "van", "suv", "jeep", "vehicle", "bike", "bikes", "motorcycle",
    "scooter", "trailer", "boat", "rv", "cart", "house", "home", "place", "room", "crate", "kennel", "door",
    "doors", "gate", "fence", "wall", "roof", "yard", "run", "bed", "food", "bowl", "toy", "toys", "phone",
    "keys", "key", "ring", "earring", "ball", "shoe", "sock", "hair", "light", "window", "tools", "stuff",
    "rail", "rails", "railing", "handle", "print", "held", "made", "saw", "towel", "soap", "traffic", "board",
    "carro", "carros", "coche", "coches", "auto", "camioneta", "troca", "moto", "bici", "bicicleta", "casa",
    "cuarto", "puerta", "porton", "barda", "cerca", "techo", "pared", "ventana", "llave", "llaves",
    "obra", "nail", "nails", "sink", "pedal",
];
/// Parts of a body.
#[rustfmt::skip]
pub(super) const BODY: &[&str] = &[
    "leg", "legs", "arm", "arms", "hand", "hands", "finger", "fingers", "fingertip", "thumb", "thumbs",
    "foot", "feet", "toe", "toes", "head", "face", "neck", "shoulder", "knee", "ankle", "wrist", "elbow",
    "chest", "nose", "eye", "eyes", "ear", "mouth", "throat", "chin", "forehead", "skull", "hip", "rib",
    "ribs", "shin", "heel", "stomach", "thigh", "tail", "paw", "paws", "pierna", "piernas", "brazo", "brazos",
    "mano", "manos", "dedo", "dedos", "pie", "pies", "cabeza", "cara", "cuello", "hombro", "rodilla",
    "tobillo", "muneca", "codo", "cadera", "nariz", "ojo", "ojos", "boca", "frente", "costilla", "costillas", "pecho",
    "cola", "pata", "patas",
];
/// The parts whose harm is grave however it is told.
#[rustfmt::skip]
pub(super) const HEAD: &[&str] = &[
    "head", "face", "neck", "eye", "eyes", "chest", "throat", "skull", "cabeza", "cara", "cuello", "ojo",
    "ojos", "pecho",
];
/// Parts nothing else has, so they count without an owner ("finger stuck in the drain").
pub(super) const FINGERS: &[&str] = &["finger", "fingers", "thumb", "toe", "toes", "dedo", "dedos"];
/// Harm a being is in.
#[rustfmt::skip]
pub(super) const HARMED: &[&str] = &[
    "hurt", "injured", "wounded", "trapped", "pinned", "bleeding", "unconscious", "unresponsive",
    "electrocuted", "drowning", "choking", "suffocating", "impaled", "crushed", "collapsed", "fainted",
    "atrapado", "atrapada", "atrapados", "atrapadas", "herido", "herida", "heridos", "heridas", "lastimado",
    "lastimada", "lastimados", "lesionado", "lesionada", "sangrando", "desangrando", "desangrandose",
    "inconsciente", "desmayado", "desmayada", "electrocutado", "electrocutada", "ahogando", "ahogandose",
    "asfixiando", "drowned", "traped", "trappd", "electricuted", "unconcious", "unconsious", "inconsiente", "inconciente", "bleading", "aplastado", "aplastada", "prensado", "prensada",
];
/// The ones that hold a being fast, which also say it with no subject ("trapped under the deck").
#[rustfmt::skip]
pub(super) const TRAPPED: &[&str] = &["trapped", "traped", "trappd", "pinned", "atrapado", "atrapada", "atrapados", "atrapadas"];
/// Harm only when it was done to the being: "my son was hit by a car", never "my son hit the wall".
#[rustfmt::skip]
pub(super) const STRUCK_BY: &[&str] = &[
    "hit", "struck", "cut", "burned", "burnt", "bitten", "bit", "shot", "stabbed", "attacked", "smashed",
    "squished", "golpeado", "golpeada", "atropellado", "atropellada", "mordido", "mordida", "quemado",
    "quemada", "knocked", "run", "chopped", "severed", "stung", "picado", "picada"];
/// The ones a pest job is told with ("my son got stung, need the nest removed").
pub(super) const STINGS: &[&str] = &["stung", "picado", "picada"];
/// Held fast, harm only with a place ("stuck under the deck") or for a part of a body.
#[rustfmt::skip]
pub(super) const STUCK: &[&str] = &[
    "stuck", "caught", "wedged", "jammed", "locked", "atorado", "atorada", "atorados", "atascado", "atascada",
    "encerrado", "encerrada", "encerrados", "atrancado", "atoro"];
/// "In", "under" and the like, right after [`STUCK`].
#[rustfmt::skip]
pub(super) const PLACED: &[&str] = &[
    "in", "inside", "under", "underneath", "beneath", "between", "behind", "down", "en", "dentro", "adentro",
    "debajo", "bajo", "abajo", "entre",
];
/// High places and water, for "stuck on the roof" and "fell off the ladder".
#[rustfmt::skip]
pub(super) const HEIGHTS: &[&str] = &[
    "roof", "ladder", "balcony", "scaffold", "scaffolding", "tree", "attic", "ceiling", "window", "rafters",
    "loft", "stairs", "staircase", "deck", "pool", "well", "hole", "pit", "septic", "tank", "lake", "river",
    "canal", "manhole", "shaft", "lift", "cliff", "ledge", "elevator", "techo", "escalera", "escaleras", "azotea",
    "balcon", "andamio", "arbol", "atico", "ventana", "alberca", "piscina", "pozo", "hoyo", "lago", "canal",
    "segundo", "second", "barranco",
];
/// Talk of being trapped or stuck that names no danger ("trapped in a contract", "stuck at work").
#[rustfmt::skip]
pub(super) const NO_PLACE: &[&str] = &[
    "contract", "contracts", "lease", "loan", "mortgage", "agreement", "deal", "timeshare", "warranty",
    "marriage", "relationship", "job", "meeting", "meetings", "phone", "call", "traffic", "payment",
    "payments", "plan", "hoa", "cycle", "loop", "situation", "limbo", "work", "line", "middle", "position",
    "past", "rut", "town", "city", "state", "school", "airport", "hotel", "hospital", "office", "driveway",
    "parking", "road", "street", "mode", "rain", "lie", "quote", "quotes", "bid", "bids", "price", "prices",
    "decision", "options", "choices", "colors", "two", "three", "bed", "heat", "way", "ways", "act", "at",
    "for", "on", "contrato", "deuda", "trafico", "trabajo", "junta", "cita", "calor", "hipoteca", "precio",
    "rate", "all", "summer", "phoenix", "vegas", "kingman", "parker", "california", "bind", "pickle", "jail", "court", "hold", "rental", "motel", "airbnb"];
/// A home, where "I'm stuck in the house with no AC" is talk unless the way out is blocked.
pub(super) const HOMES: &[&str] = &["house", "home", "apartment", "condo", "casa", "apartamento"];
/// A blow told as a habit is a repair ("I hit my head on it all the time").
pub(super) const HABIT: &[&str] = &["time", "times", "often", "always"];
/// Money and feelings after a harm word ("hurt by the price", "hit with a bill").
#[rustfmt::skip]
pub(super) const TALK: &[&str] = &[
    "price", "prices", "pricing", "quote", "quotes", "estimate", "bill", "bills", "cost", "costs", "fee",
    "fees", "charge", "invoice", "wallet", "budget", "credit", "business", "economy", "inflation", "taxes",
    "news", "feelings", "financially", "money", "tariffs", "scam", "scammer", "review", "reviews",
    "precio", "precios", "cuenta", "noticia",
];
/// What hits a house or a purse when "we" were hit.
#[rustfmt::skip]
pub(super) const WEATHER: &[&str] = &[
    "storm", "storms", "hail", "monsoon", "wind", "flood", "contractor", "company", "tormenta", "granizo",
];
/// People a caller can't get out to the house, or out of it: a plumber, a tenant.
#[rustfmt::skip]
pub(super) const SENT_OUT: &[&str] = &[
    "someone", "somebody", "person", "people", "guy", "man", "contractor", "plumber", "electrician", "roofer",
    "painter", "handyman", "landscaper", "worker", "workers", "tenant", "tenants", "roommate", "guest",
    "guests", "customer",
];
/// What a person bleeds as a job: brakes, radiators, a line.
#[rustfmt::skip]
pub(super) const BLED: &[&str] = &[
    "brake", "brakes", "radiator", "radiators", "line", "lines", "air", "valve", "valves", "money", "cash",
    "system", "the", "my", "our",
];
/// Words between a being and its harm that say nothing against it.
#[rustfmt::skip]
pub(super) const LINKS: &[&str] = &[
    "is", "are", "am", "m", "re", "s", "was", "were", "been", "being", "got", "has", "have", "had", "still",
    "just", "really", "badly", "bad", "seriously", "severely", "pretty", "very", "all", "now", "also", "who",
    "thats", "seems", "looks", "half", "completely", "lying", "laying", "down", "there", "stuck", "trapped",
    "pinned", "hurt", "injured", "bleeding", "currently", "become", "maybe", "probably", "esta", "estan",
    "estaba", "quedo", "quedaron", "se", "ha", "sigue", "muy", "todavia", "aun", "mal", "bien", "ya", "fue",
    "salio", "resulto", "ahorita", "que",
];
/// The links that say the harm was done to the being.
#[rustfmt::skip]
pub(super) const DONE: &[&str] = &[
    "is", "are", "am", "m", "re", "was", "were", "been", "being", "got", "gets", "esta", "estan", "fue",
    "quedo", "quedaron", "estaba", "salio", "resulto",
];
/// The links that say it is so now.
pub(super) const NOW: &[&str] = &["is", "are", "am", "still", "esta", "estan", "sigue", "now"];
/// "Might be hurt" is a doubt about someone now, so it counts; "could get hurt" does not.
pub(super) const MAY: &[&str] = &["may", "might", "could", "must", "puede", "podria", "debe"];
/// Words that join harm to a being named before them ("fell and is trapped").
pub(super) const JOINS: &[&str] = &["and", "but", "then", "so", "y", "e", "pero"];
/// Words that cannot be a name between a being and its harm ("my son Jake is trapped").
#[rustfmt::skip]
pub(super) const NOT_A_NAME: &[&str] = &[
    "not", "isnt", "wasnt", "arent", "werent", "never", "didnt", "doesnt", "dont", "hasnt", "wont", "cant",
    "cannot", "no", "nor", "almost", "nearly", "can", "will", "would", "should", "could", "may", "might",
    "to", "gonna", "get", "gets", "getting", "recently", "already", "previously", "once", "said", "says",
    "thinks", "think", "thought", "wants", "keeps", "always", "sometimes", "often", "from", "with", "without",
    "of", "for", "about", "if", "before", "until", "casi", "nunca", "dice", "a", "al", "the", "la", "el",
    "lo", "it", "its", "in", "on", "under", "that", "feel", "feels", "feeling", "be",
];
/// "No" and its like right before the being or its harm.
#[rustfmt::skip]
pub(super) const NONE: &[&str] = &[
    "nobody", "nobodys", "none", "neither", "noone", "never", "nadie", "ninguno", "ninguna", "ningun",
    "without", "sin", "not", "didnt", "wasnt", "werent", "isnt", "arent", "dont", "doesnt", "almost",
    "nearly", "casi", "nunca",
];
/// Words that make the harm a worry about later, right before the being.
#[rustfmt::skip]
pub(super) const WORRIES: &[&str] = &[
    "before", "until", "unless", "avoid", "prevent", "case", "if", "lest", "antes", "evitar", "si", "caso",
];
/// Words that make it an old story, right before the being ("since my husband got hurt").
pub(super) const STORIES: &[&str] = &[
    "since", "after", "when", "ever", "desde", "cuando", "despues",
];
/// "I don't know if he's hurt" is a doubt about now, so its "if" is no worry.
pub(super) const UNSURE: &[&str] = &[
    "know", "sure", "see", "tell", "check", "se", "seguro", "segura",
];
/// Words before a verb of harm that keep it from having happened.
#[rustfmt::skip]
pub(super) const NOT_DONE: &[&str] = &[
    "not", "didnt", "didn", "doesnt", "dont", "never", "wont", "wouldnt", "almost", "nearly", "could", "can",
    "might", "may", "will", "would", "ll", "should", "to", "gonna", "always", "keep", "keeps", "every",
    "sometimes", "constantly", "going", "casi", "nunca", "puede", "podria", "va", "sin", "without", "cant",
    "please", "nadie", "nobody", "someday",
];
/// A thing or a being that fell on someone.
#[rustfmt::skip]
pub(super) const DROPS: &[&str] = &[
    "fell", "fel", "fallen", "collapsed", "crashed", "landed", "dropped", "came", "caved", "tipped", "rolled",
    "ran", "run", "backed", "slammed", "toppled", "cayo", "callo", "cayeron", "desplomo", "derrumbo", "closed", "shut", "falling", "shattered"];
/// Words between the fall and "on".
#[rustfmt::skip]
pub(super) const DROP_WORDS: &[&str] = &[
    "down", "right", "hard", "straight", "directly", "back", "in", "crashing", "over", "shut", "closed", "all",
];
/// On someone.
pub(super) const ON: &[&str] = &[
    "on", "onto", "over", "into", "atop", "sobre", "encima", "arriba",
];
/// Verbs of a fall by a being.
pub(super) const FELL: &[&str] = &[
    "fell", "fel", "fallen", "falling", "cayo", "callo", "cai", "cayeron",
];
/// Out of or into a height.
#[rustfmt::skip]
pub(super) const OUT_OF: &[&str] = &[
    "off", "from", "through", "out", "into", "in", "down", "of", "de", "del", "desde", "en", "por", "a", "al",
];
/// Verbs whose object is hurt, a whole being or a part of a body.
#[rustfmt::skip]
pub(super) const HARMS: &[&str] = &[
    "hit", "struck", "knocked", "smashed", "crushed", "pinned", "trapped", "squished", "flattened", "smacked",
    "whacked", "bit", "attacked", "stabbed", "shot", "crushing", "pinning", "squishing", "mauled", "cut", "caught", "whipped", "kicked",
    "burned", "burnt", "scalded", "stung",
];
/// The ones that hurt even "me" with no part of a body named: "hit me up" and "hit me back" are talk.
pub(super) const HOLDS: &[&str] = &[
    "crushed",
    "pinned",
    "trapped",
    "flattened",
    "crushing",
    "pinning",
];
/// Verbs that open a wound in a part of a body ("cut my hand").
#[rustfmt::skip]
pub(super) const WOUNDS: &[&str] = &[
    "cut", "sliced", "gashed", "severed", "ripped", "chopped", "took", "slammed", "pinched",
    "jammed", "caught", "shut", "closed", "punctured", "sawed", "mangled", "lost", "corto", "corte", 
    "machuco", "machuque", "aplasto", "atoro", "atore", "prenso", "atrapo", "arranco", "pego",
    "golpeo", "golpee", "mordio",
];
/// Verbs often told of a small harm or as the reason for a job ("I burned my hand", "I broke my leg,
/// need my lawn mowed"): they count for the head, or beside a [`SEVERE`] word.
#[rustfmt::skip]
pub(super) const INJURES: &[&str] = &[
    "hurt", "broke", "broken", "injured", "fractured", "sprained", "dislocated", "cracked", "busted",
    "burned", "burnt", "quemo", "queme",
    "lastimo", "lastime", "quebro", "quebre", "rompio", "rompi", "fracturo", "fracture",
];
/// Words before a verb of harm that are no thing which did it ("I just broke", "he has hurt").
#[rustfmt::skip]
pub(super) const NOT_THINGS: &[&str] = &[
    "i", "he", "she", "we", "they", "you", "yo", "el", "ella", "just", "has", "have", "had", "recently", "also",
    "ive", "and", "y", "then", "who", "que", "really", "badly", "already", "accidentally", "se", "ya", "once",
    "when", "because", "so", "but", "since", "after", "never", "name", "removed",
];
/// How bad it is.
#[rustfmt::skip]
pub(super) const SEVERE: &[&str] = &[
    "bad", "badly", "bleeding", "blood", "fell", "falling", "deep", "severe", "severely", "emergency", "just",
    "sangre", "sangrando", "feo", "cayo", "mucho", "emergencia",
];
/// Spanish verbs of harm to oneself or to the one named after them.
#[rustfmt::skip]
pub(super) const HARMS_ES: &[&str] = &[
    "lastimo", "corto", "golpeo", "quemo", "electrocuto", "desmayo", "ahogo", "ahoga", "hirio", "accidento",
    "desmaya", "aplasto", "atropello", "mordio", "atrapo", "prenso", "tumbo", "pego", "electrocute",
    "lastime", "desmaye", "pico", "atropellaron", "mordieron", "aplastaron",
];
/// The ones that hurt whoever "me", "le" or "lo" is, with nothing more.
pub(super) const HARMS_ALONE_ES: &[&str] =
    &["aplasto", "atropello", "mordio", "prenso", "atrapo", "pico"];
/// The hurt one, before the Spanish verb.
pub(super) const CLITICS: &[&str] = &["me", "nos", "le", "les", "lo", "la", "los", "las", "se"];
/// "Can't", "isn't" and "stopped" before "breathing" or "moving".
#[rustfmt::skip]
pub(super) const CANT: &[&str] = &[
    "isnt", "not", "wont", "cant", "cannot", "stopped", "quit", "couldnt", "doesnt", "barely", "aint", "no",
    "arent", "hardly", "apenas",
];
/// Signs of life, gone.
#[rustfmt::skip]
pub(super) const LIFE: &[&str] = &[
    "breathing", "breathe", "breath", "breathin", "respira", "respirar", "respirando", "respiran", "despierta",
    "despertar", "reacciona",
];
/// Signs a machine or a door shows too, so a being must be the one.
#[rustfmt::skip]
pub(super) const MOTION: &[&str] = &[
    "moving", "move", "wake", "waking", "responding", "responde", "mueve", "moverse", "moverme", "mover",
    "levantarse", "levanta", "levantar", "levantarme", "pararse",
];
/// Words that may follow [`MOTION`] and leave it whole: "isn't moving at all", never "isn't moving air".
#[rustfmt::skip]
pub(super) const WHOLE: &[&str] = &[
    "", "|", "at", "and", "or", "help", "please", "his", "her", "my", "their", "much", "up", "now", "anymore",
    "y", "ni", "la", "las", "el", "los", "nada", "ayuda", "he", "she", "what", "we", "after", "because", "to",
    "i", "on", "under", "from",
];
/// Words that say the way out is shut.
#[rustfmt::skip]
pub(super) const SHUT: &[&str] = &[
    "cant", "cannot", "wont", "jammed", "blocked", "broken", "locked", "abre", "salir", "bloqueada", "trabada",
    "smoke", "flood", "couldnt",
];
/// Calls for help before a report with no subject ("help trapped in the attic").
#[rustfmt::skip]
pub(super) const HELP: &[&str] = &[
    "help", "please", "hi", "hello", "hey", "emergency", "ayuda", "auxilio", "urgent", "urgente", "favor", "hola",
];
/// Words after a being that leave it whole ("fell on my sons and").
#[rustfmt::skip]
pub(super) const GOES_ON: &[&str] = &[
    "", "|", "and", "in", "at", "on", "while", "when", "he", "she", "hes", "shes", "they", "now", "help",
    "please", "is", "are", "was", "has", "who", "but", "we", "i", "from", "yesterday", "today", "need", "cant",
    "last", "this", "just", "as", "the", "with", "by", "y", "en", "ayuda", "cuando", "esta", "no", "con",
    "badly", "really", "under", "outside", "inside", "out", "off", "over", "so", "because", "send", "its",
    "tonight", "there", "down", "por", "hoy", "ayer", "necesito", "se", "que", "ahorita", "unconscious", "hard",
];
/// Electric things a person is shocked by; "shocked by the price" names none.
#[rustfmt::skip]
pub(super) const SHOCKERS: &[&str] = &[
    "outlet", "plug", "cord", "switch", "breaker", "panel", "wire", "wires", "wiring", "electric", "electrical",
    "electricity", "socket", "lamp", "light", "appliance", "dryer", "washer", "stove", "oven", "fridge",
    "pool", "faucet", "shower", "meter", "generator", "heater",
];
/// Whole phrases that report it with no subject.
#[rustfmt::skip]
pub(super) const PHRASES: &[&str] = &[
    "need an ambulance", "send an ambulance", "call an ambulance", "necesito una ambulancia",
    "necesitamos una ambulancia", "manden una ambulancia", "llamen una ambulancia", "a lot of blood",
    "lots of blood", "so much blood", "blood everywhere", "losing blood", "mucha sangre", "perdiendo sangre",
    "me dio una descarga", "le dio una descarga", "le dio toques", "toque electrico", "toques electricos", "wont stop bleeding", "cant stop the bleeding",
    "wont stop the bleeding", "no para de sangrar", "no deja de sangrar", "cant feel my legs", "cant feel my leg", "no siento las piernas", "me esta aplastando", "nos esta aplastando", "lo esta aplastando", "la esta aplastando"];
/// "Nobody is hurt" and its like, which clear a fall or a blow but never someone trapped or bleeding.
/// Each says it of everyone or of the one just named: "I'm ok but the tree fell on my husband" is not
/// here.
#[rustfmt::skip]
pub(super) const UNHURT: &[&str] = &[
    "nobody hurt", "nobody was hurt", "nobody is hurt", "nobody got hurt", "nobodys hurt", "no one hurt",
    "no one was hurt", "no one is hurt", "no one got hurt", "no ones hurt", "none of us", "everyone is ok",
    "everyone is okay", "everyone is fine", "everyones ok", "everyones fine", "everybody is ok",
    "everybody is fine", "hes ok", "hes okay", "hes fine", "he is ok", "he is fine", "he was fine", "hes not hurt",
    "he isnt hurt", "he wasnt hurt", "shes ok", "shes okay", "shes fine", "she is ok", "she is fine",
    "she was fine", "shes not hurt", "she isnt hurt", "she wasnt hurt", "todos estan bien",
    "todos estamos bien", "nadie herido", "nadie esta herido", "nadie salio herido", "nadie se lastimo",
    "no se lastimo", "no paso nada",
];
/// The person is getting better, so "hurt" is an old injury.
#[rustfmt::skip]
pub(super) const HEALING: &[&str] = &[
    "recovering", "recovery", "surgery", "healing", "rehab", "therapy", "cirugia", "recuperando",
    "recuperandose", "terapia",
];
/// A length of time that makes the harm old before "ago" or after "hace"; never minutes or hours.
#[rustfmt::skip]
pub(super) const LONG: &[&str] = &[
    "day", "days", "week", "weeks", "month", "months", "year", "years", "yrs", "while", "dia", "dias",
    "semana", "semanas", "mes", "meses", "ano", "anos",
];
/// What "last" makes old: "last night" is not here.
#[rustfmt::skip]
pub(super) const LAST: &[&str] = &[
    "week", "month", "year", "summer", "winter", "spring", "fall", "season", "january", "february", "march",
    "april", "may", "june", "july", "august", "september", "october", "november", "december",
];

/// Limbs, which a message may name with no "my" ("hand stuck in the disposal").
pub(super) const LIMBS: &[&str] = &[
    "hand", "hands", "arm", "foot", "leg", "mano", "brazo", "pie", "pierna",
];
/// Where someone "locked in" is shut in, unlike "locked in a price".
#[rustfmt::skip]
pub(super) const CLOSED_IN: &[&str] = &[
    "car", "truck", "van", "suv", "vehicle", "trunk", "bathroom", "bedroom", "room", "closet", "garage", "shed",
];
/// Words of a job. Beside one, a fall or a broken bone is the reason for it. No "-ing" word: "he was
/// painting and fell" asks for nothing.
#[rustfmt::skip]
pub(super) const WORK: &[&str] = &[
    "mow", "mowed", "lawn", "yard", "weeds", "grab", "bar", "bars", "rail", "rails", "railing", "railings",
    "handrail", "handrails", "banister", "ramp", "ramps", "install", "installed", "replace", "replaced", "repair", "repaired", "fix", "fixed",
    "quote", "quotes", "estimate", "estimates", "bid", "build", "built", "clean", "cleaned", "hire", "busco", "remodel", "paint", "painted", "trim", "trimmed", "haul", "hauled",
    "recommend", "looking", "job", "jobs", "price", "prices", "cost", "schedule", "appointment", "new", "remove", "removed",
    "spray", "sprayed", "exterminator", "pest", "sanded", "pasto", "jardin", "yarda", "barra", "barras",
    "barandal", "rampa", "instalar", "instalen", "cambiar", "cambien", "reparar", "reparen", "arreglar",
    "arreglen", "cotizacion", "presupuesto", "precio", "limpiar", "limpien", "pintar", "pinten", "jardinero", "plomero",
    "nuevo", "nueva", "quiten", "fumigar", "buscando", "buscamos",
];
/// The same in two words.
pub(super) const WORK_PHRASES: &[(&str, &str)] = &[
    ("walk", "in"),
    ("how", "much"),
    ("help", "moving"),
    ("need", "a"),
    ("need", "an"),
    ("need", "two"),
    ("help", "with"),
    ("help", "mowing"),
    ("help", "cleaning"),
];
/// Words that keep it an emergency beside a job.
pub(super) const URGENT: &[&str] = &[
    "911",
    "hurry",
    "ambulance",
    "ambulancia",
    "paramedics",
    "paramedic",
    "medic",
    "doctor",
];
/// Before "and fell", with the one who fell before them.
#[rustfmt::skip]
pub(super) const SLIPS: &[&str] = &[
    "slipped", "tripped", "stumbled", "fainted", "lost", "was", "went", "climbed", "resbalo", "tropezo",
    "estaba",
];
/// "Fell asleep", "fell behind on rent" and the like, which are no fall.
#[rustfmt::skip]
pub(super) const FELL_IDIOMS: &[&str] = &[
    "asleep", "behind", "for", "short", "sick", "ill", "apart", "bien", "mal", "gordo", "victim", "a", "an", "the",
    "that", "those",
];
/// Where a fall told with no "I" is a person's ("fell off the ladder, can't get up").
#[rustfmt::skip]
pub(super) const FALL_PLACES: &[&str] = &[
    "ladder", "scaffold", "scaffolding", "stairs", "roof", "shower", "tub", "bathtub", "bathroom",
];
/// What a person "drowns in" as talk.
#[rustfmt::skip]
pub(super) const CHORES: &[&str] = &[
    "weeds", "leaves", "debt", "work", "paperwork", "laundry", "stuff", "junk", "trash", "clutter", "boxes",
    "projects", "repairs", "chores",
];
/// What bites as a pest job ("my dog was attacked by fleas").
pub(super) const PESTS: &[&str] = &[
    "fleas",
    "ticks",
    "bugs",
    "mosquitoes",
    "mosquitos",
    "pulgas",
    "chinches",
];
/// The ones who, "stuck" with nothing more, are held fast somewhere: a small child or a pet.
#[rustfmt::skip]
pub(super) const SMALL: &[&str] = &[
    "baby", "toddler", "kid", "child", "son", "daughter", "dog", "cat", "kitten", "puppy", "bebe", "hijo", "hija",
    "perro", "gato",
];
/// Down, not by choice, when a fall or a stillness stands near ("laying on the ground not moving").
pub(super) const LYING: &[&str] = &["lying", "laying", "still", "tirado", "tirada"];
/// Where one lies.
pub(super) const FLOORS: &[&str] = &["floor", "ground", "piso", "suelo"];
/// Signs that the one who lies there is hurt.
#[rustfmt::skip]
pub(super) const STILL: &[&str] = &[
    "moving", "unconscious", "unresponsive", "responding", "fell", "help", "cayo", "mueve", "inconsciente", "ayuda",
];
/// A bone that is broken.
pub(super) const BROKEN: &[&str] = &[
    "broken",
    "fractured",
    "broke",
    "dislocated",
    "rota",
    "roto",
    "quebrada",
    "quebrado",
    "fracturada",
    "fracturado",
];
/// Things that go into a hand or a foot.
pub(super) const SHARP: &[&str] = &[
    "nail", "nails", "glass", "needle", "knife", "hook", "clavo", "vidrio", "vidrios", "cuchillo",
];
/// Things that pin the one under them once they came down.
#[rustfmt::skip]
pub(super) const HEAVY: &[&str] = &[
    "car", "truck", "van", "rv", "trailer", "tractor", "tree", "door", "gate", "wall", "roof", "beam", "carro",
    "coche", "camioneta", "troca", "arbol", "puerta", "porton", "pared", "techo", "barda",
];

/// Every list, for the test that no street name is written into the matcher (D-2202).
#[cfg(test)]
#[rustfmt::skip]
pub(crate) const ALL: &[&[&str]] = &[
    LIVING, SUBJECTS, SUBJECTS_ARE, SPEAKER, OBJECTS, OWNERS, DETERMINERS, ADJECTIVES, THINGS, BODY, HEAD, FINGERS, HARMED,
    TRAPPED, STRUCK_BY, STUCK, PLACED, HEIGHTS, NO_PLACE, HOMES, HABIT, TALK, WEATHER, SENT_OUT, BLED, LINKS, DONE, NOW, MAY, JOINS,
    NOT_A_NAME, NONE, WORRIES, STORIES, UNSURE, NOT_DONE, DROPS, DROP_WORDS, ON, FELL, OUT_OF, HARMS, HOLDS,
    WOUNDS, INJURES, NOT_THINGS, SEVERE, HARMS_ES, HARMS_ALONE_ES, CLITICS, CANT, LIFE, MOTION, WHOLE, SHUT, HELP, GOES_ON,
    SHOCKERS, PHRASES, UNHURT, HEALING, LONG, LAST,
    STINGS, LIMBS, CLOSED_IN, WORK, URGENT, SLIPS, FELL_IDIOMS, BROKEN, SHARP, HEAVY, FALL_PLACES, CHORES, PESTS, SMALL, LYING, FLOORS, STILL,
];
