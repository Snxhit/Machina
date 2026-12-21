#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ElementType {
    Empty,
    Sand,
    Water,
    Steam,
    Wall,
    Heat,
    Oil,
}

impl ElementType {
    pub fn color(self) -> [u8; 4] {
        match self {
            Self::Empty => [0, 0, 0, 255],
            Self::Sand => [194, 177, 128, 255],
            Self::Water => [14, 135, 204, 255],
            Self::Steam => [232, 239, 239, 255],
            Self::Wall => [110, 110, 110, 255],
            Self::Heat => [247, 55, 24, 255],
            Self::Oil => [120, 82, 30, 255],
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Empty => "ERASE",
            Self::Sand => "SAND",
            Self::Water => "WATER",
            Self::Steam => "STEAM",
            Self::Wall => "WALL",
            Self::Heat => "HEAT",
            Self::Oil => "OIL",
        }
    }

    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Empty),
            1 => Some(Self::Sand),
            2 => Some(Self::Water),
            3 => Some(Self::Steam),
            4 => Some(Self::Wall),
            5 => None,
            6 => Some(Self::Oil),
            7 => Some(Self::Heat),
            _ => None,
        }
    }

    pub fn to_u8(self) -> u8 {
        match self {
            Self::Empty => 0,
            Self::Sand => 1,
            Self::Water => 2,
            Self::Steam => 3,
            Self::Wall => 4,
            Self::Oil => 6,
            Self::Heat => 7,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Cell {
    pub element_type: ElementType,
    pub color: [u8; 4],
    pub vel_y: f32,
    pub temp: f32,
}

impl Cell {
    pub fn empty() -> Self {
        Self {
            element_type: ElementType::Empty,
            color: [0, 0, 0, 255],
            vel_y: 0.0,
            temp: 25.0,
        }
    }
}