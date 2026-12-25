use crate::util::Rng;

const F: &[&str] = &["Ada", "Aldis", "Alva", "Anwen", "Asta", "Avis", "Bera", "Birgit", "Brenna", "Cecily", "Dagny", "Edda", "Edith", "Eira", "Elfrun", "Elin", "Embla", "Esther", "Frida", "Gerda", "Gisla", "Greta", "Gudrun", "Hedda", "Helga", "Hild", "Idunn", "Ingrid", "Isolde", "Jorunn", "Kari", "Liv", "Lufa", "Mabel", "Marta", "Maud", "Merewyn", "Mildred", "Nanna", "Nessa", "Oda", "Olwen", "Petra", "Ragna", "Rowena", "Runa", "Sif", "Signy", "Sigrid", "Solveig", "Sunniva", "Svea", "Thora", "Tilda", "Tove", "Unn", "Vigdis", "Wilda", "Wynn", "Ylva"];
const M: &[&str] = &["Alden", "Alfred", "Anders", "Arn", "Aske", "Bard", "Birger", "Bjarne", "Bram", "Cedric", "Colm", "Dag", "Edmund", "Egil", "Einar", "Eirik", "Eskil", "Finn", "Folke", "Garth", "Geir", "Godric", "Gorm", "Gunnar", "Hakon", "Halvard", "Harald", "Hew", "Ivar", "Jarle", "Joren", "Kettil", "Knut", "Leif", "Magnus", "Njal", "Odd", "Olaf", "Orm", "Osric", "Oswin", "Ragnar", "Roald", "Rolf", "Sigurd", "Skarde", "Snorri", "Stig", "Sven", "Sweyn", "Tarn", "Thorstein", "Tor", "Trygve", "Ulf", "Vidar", "Wat", "Wilfred", "Wulf", "Yngvar"];
const S1: &[&str] = &["Ash", "Birch", "Black", "Brook", "Clay", "Crow", "Elder", "Fair", "Fern", "Fox", "Frost", "Gold", "Grey", "Hare", "Hazel", "Heath", "Long", "Moss", "Nettle", "Oak", "Otter", "Raven", "Reed", "Rook", "Salt", "Stone", "Swift", "Thorn", "Under", "Wren"];
const S2: &[&str] = &["acre", "bank", "beck", "croft", "dale", "field", "gate", "hand", "hill", "low", "man", "mantle", "mere", "root", "shaw", "stock", "ward", "water", "well", "wood"];
const V1: &[&str] = &["Alder", "Amber", "Apple", "Barrow", "Bramble", "Cinder", "Dun", "Eagle", "East", "Elm", "Fal", "Fen", "Gull", "Harrow", "Hearth", "Hollow", "Holm", "Kings", "Lamb", "Lark", "Marsh", "Mill", "North", "Penny", "Quiet", "Rowan", "Sand", "Selk", "Silver", "Storm", "Thistle", "Tarn", "Whit", "Wind", "Winter", "Yarrow"];
const V2: &[&str] = &["by", "bury", "combe", "fell", "ford", "ham", "haven", "holt", "keld", "ley", "mouth", "ness", "stead", "thorpe", "thwaite", "ton", "wick", "worth"];

pub fn first(r: &mut Rng, female: bool) -> String {
    r.pick(if female { F } else { M }).to_string()
}
pub fn sur(r: &mut Rng) -> String {
    format!("{}{}", r.pick(S1), r.pick(S2))
}
pub fn village(r: &mut Rng) -> String {
    format!("{}{}", r.pick(V1), r.pick(V2))
}
