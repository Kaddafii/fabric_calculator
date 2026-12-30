use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrderStatus {
    Draft,
    Completed,
}

impl OrderStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Completed => "completed",
        }
    }

    pub fn from_db(s: &str) -> Option<Self> {
        match s {
            "draft" => Some(Self::Draft),
            "completed" => Some(Self::Completed),
            _ => None,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Draft => "Berjalan",
            Self::Completed => "Selesai",
        }
    }
}

impl fmt::Display for OrderStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CostCalculationType {
    PerPcs,
    PerUnit,
    Percentage,
}

impl CostCalculationType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::PerPcs => "per_pcs",
            Self::PerUnit => "per_unit",
            Self::Percentage => "percentage",
        }
    }

    pub fn from_db(s: &str) -> Option<Self> {
        match s {
            "per_pcs" => Some(Self::PerPcs),
            "per_unit" => Some(Self::PerUnit),
            "percentage" => Some(Self::Percentage),
            _ => None,
        }
    }

    pub fn is_nominal(&self) -> bool {
        matches!(self, Self::PerPcs | Self::PerUnit)
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::PerPcs => "Per Pcs",
            Self::PerUnit => "Per Unit",
            Self::Percentage => "Persentase",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GarmentSize {
    Xs,
    S,
    M,
    L,
    Xl,
    Xxl,
    Os,
}

impl GarmentSize {
    pub const ALL: [Self; 7] = [
        Self::Xs,
        Self::S,
        Self::M,
        Self::L,
        Self::Xl,
        Self::Xxl,
        Self::Os,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Xs => "xs",
            Self::S => "s",
            Self::M => "m",
            Self::L => "l",
            Self::Xl => "xl",
            Self::Xxl => "xxl",
            Self::Os => "os",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Xs => "XS",
            Self::S => "S",
            Self::M => "M",
            Self::L => "L",
            Self::Xl => "XL",
            Self::Xxl => "XXL",
            Self::Os => "OS",
        }
    }
}
