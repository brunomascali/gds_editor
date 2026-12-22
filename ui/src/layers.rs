const OUTLINE_LAYER: i16 = 235;

pub fn name(layer: i16) -> String {
    match freepdk45(layer) {
        Some((name, _)) => name.to_string(),
        None => format!("Layer {layer}"),
    }
}

pub fn color(layer: i16) -> Option<u32> {
    freepdk45(layer).map(|(_, color)| color)
}

pub fn is_filled(layer: i16) -> bool {
    layer != OUTLINE_LAYER
}

fn freepdk45(layer: i16) -> Option<(&'static str, u32)> {
    let info = match layer {
        1 => ("active", 0x00cc66),
        2 => ("pwell", 0xff8000),
        3 => ("nwell", 0x00cc66),
        4 => ("nimplant", 0x00cc66),
        5 => ("pimplant", 0xff8000),
        6 => ("vtg", 0x0000ff),
        7 => ("vth", 0x0000ff),
        8 => ("thkox", 0xffff00),
        9 => ("poly", 0xff0000),
        10 => ("contact", 0x802626),
        11 => ("metal1", 0x0000ff),
        12 => ("via1", 0xff00ff),
        13 => ("metal2", 0xff00ff),
        14 => ("via2", 0x39bfff),
        15 => ("metal3", 0x00ffff),
        16 => ("via3", 0xffe6bf),
        17 => ("metal4", 0xffffcc),
        18 => ("via4", 0x0000ff),
        19 => ("metal5", 0x39bfff),
        20 => ("via5", 0xffff00),
        21 => ("metal6", 0xd9cc00),
        22 => ("via6", 0xff00ff),
        23 => ("metal7", 0x00ff00),
        24 => ("via7", 0x39bfff),
        25 => ("metal8", 0xffffff),
        26 => ("via8", 0xffffcc),
        27 => ("metal9", 0xffe6bf),
        28 => ("via9", 0x0000ff),
        29 => ("metal10", 0xff8000),
        63 => ("IP", 0xddff00),
        235 => ("outline", 0xffffff),
        239 => ("comment", 0x9900e6),
        _ => return None,
    };
    Some(info)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_layers_use_freepdk45_names_and_colors() {
        assert_eq!((name(2).as_str(), color(2)), ("pwell", Some(0xff8000)));
        assert_eq!((name(3).as_str(), color(3)), ("nwell", Some(0x00cc66)));
        assert_eq!((name(10).as_str(), color(10)), ("contact", Some(0x802626)));
        assert_eq!((name(29).as_str(), color(29)), ("metal10", Some(0xff8000)));
    }

    #[test]
    fn unknown_layers_fall_back_to_their_number() {
        assert_eq!(name(99), "Layer 99");
        assert_eq!(color(99), None);
    }
}
