use std::{collections::HashMap, fmt};

use cosmwasm_schema::cw_serde;
use cosmwasm_std::{Addr, Uint128};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::msg::{ChestTypeConfig, HuntDifficultySettingConfig, RewardConfig};


#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, JsonSchema)]
pub struct State {
    pub admin : Addr,
    pub fee_collector : Addr,
    pub bonus_key_cooldown : u64,
    pub bonus_key_cost : Uint128,
    pub main_contract : String, //Address of the Battleground contract
    pub accepted_collections : Vec<String>,
    pub local_chain_prefix : String, //Prefix of the local chain (e.g. "orai")
    pub min_lockout_time : u64,
    pub min_action_cooldown_time : u64,
    pub inu_hunt_config : InuHuntConfig,
    pub bank : ContractBank,
    pub key_costs : HashMap<String, Uint128>
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, JsonSchema)]
pub struct ContractBank {
    pub native_tokens : HashMap<String, Uint128>, //denom -> amount
    pub cw20_tokens : HashMap<String, Uint128>, //contract address -> amount
    pub nfts : Vec<NftKey> //collection address -> list of token_ids
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, JsonSchema)]
pub struct NftKey {
    pub collection : String,
    pub token_id : String
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, JsonSchema)]
pub struct UserData {
    pub address : Addr,
    pub locked_tokens : HashMap<String, Vec<String>>,
    pub redeemable_items : Vec<u32>, //Items that can be minted to an Honorais
    pub redeemable_chests : Vec<ConcreteChest>,
    pub chest_keys : Vec<ChestKey>,
    pub last_bonus_key_purchase : u64,
    pub active_hunts : Vec<u64>
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, JsonSchema)]
pub struct TokenData {
    pub collection : String,
    pub owner : Addr,
    pub token_id : String,
    pub state : TokenState,
    pub current_train_session : Option<u64>,
    pub last_hunt_game_id : Option<u64>,
    pub locked_at : u64,
    pub cooldown_from : u64
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, JsonSchema)]
pub struct TokenMetadata {
    pub collection_archetype : CollectionArchetype,
    pub name : String,
    pub description : String,
    pub token_family : TokenFamily, // e.g. "shinoid", "shinoid-master"
    pub token_attributes : HashMap<String, i16>
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, JsonSchema)]
pub enum TokenState {
    Idle,
    Unavailable
}

impl fmt::Display for TokenState {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
       match self {
           TokenState::Idle { .. }  => write!(f, "Idle"),
           TokenState::Unavailable { .. } => write!(f, "Unavailable")
       }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, JsonSchema)]
pub enum CollectionArchetype {
    Shinoid {
        address : String
    },
    ShinoidMasters {
        address : String
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, JsonSchema)]
pub enum TokenFamily {
    Neko,
    Okami,
    Inu
}

impl fmt::Display for TokenFamily {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
       match self {
           TokenFamily::Neko { .. }  => write!(f, "neko"),
           TokenFamily::Okami { .. } => write!(f, "okami"),
           TokenFamily::Inu { .. } => write!(f, "inu")
       }
    }
}

impl TokenFamily {
    pub fn from_config(family : String) -> Option<Self> {
        match family.as_str() {
            "neko" => Some(TokenFamily::Neko),
            "okami" => Some(TokenFamily::Okami),
            "inu" => Some(TokenFamily::Inu),
            _ => None, // Return None if the string doesn't match any known rarity
        }
    }
}

impl fmt::Display for CollectionArchetype {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
       match self {
           CollectionArchetype::Shinoid { .. }  => write!(f, "shinoid"),
           CollectionArchetype::ShinoidMasters { .. } => write!(f, "shinoid_master"),
       }
    }
}

impl CollectionArchetype {
    pub fn from_config(name : String, address: String) -> Option<Self> {
        match name.as_str() {
            "shinoid" => Some(CollectionArchetype::Shinoid { address: address }),
            "shinoid_master" => Some(CollectionArchetype::ShinoidMasters { address: address }),
            _ => None, // Return None if the string doesn't match any known rarity
        }
    }
}

//GAMES DATATYPES

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, JsonSchema)]
pub struct InuHuntGame {
    pub game_id : u64,
    pub user : Addr,
    pub token_id : String,
    pub token_collection : String,
    pub difficulty_level : String,
    pub difficulty : HuntDifficultySetting,
    pub board_state : [[u8; 8]; 8], //Value 0 = free cell, value 1 = final chest, value 2 = random $HONOR reward, value 3 = trap, value 4 = player visited cells
    pub current_player_position : (u8, u8),
    pub remaining_steps : u8,
    pub game_state : InuGameState,
    pub seed : u64,
    pub stuck_at : u64
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, JsonSchema)]
pub enum InuGameState {
    Ongoing,
    Stuck,
    Finished
}

impl fmt::Display for InuGameState {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
       match self {
           InuGameState::Ongoing { .. }  => write!(f, "ongoing"),
           InuGameState::Stuck { .. } => write!(f, "stuck"),
           InuGameState::Finished { .. } => write!(f, "finished"),
       }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, JsonSchema)]
pub struct InuHuntConfig {
    pub inu_hunt_cooldown_time : u64,
    pub stuck_cooldown : u64,
    pub difficulty_setting : HuntDifficulty,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, JsonSchema)]
pub struct RewardOdds {
    pub reward : Reward,
    pub odds : u16 //1% = 1000
}

impl RewardOdds {
    pub fn to_config(&self, chest : String) -> RewardConfig {
        match self.reward.reward_type.clone() {
            RewardType::Consumable { consumable_name, amount } => {
                RewardConfig {
                    target_chest: chest,
                    reward_name : self.reward.reward_name.clone(),
                    reward_id: self.reward.clone().reward_id,
                    reward_type: self.reward.clone().reward_type.to_string(),
                    odds: self.odds,
                    denom: None,
                    token_amount: None,
                    consumable_amount: Some(amount),
                    is_native: None,
                    item_catalog_id: None,
                    consumable_name : Some(consumable_name)
                }
            },
            RewardType::NFT { } => {
                RewardConfig {
                    target_chest: chest,
                    reward_name : self.reward.reward_name.clone(),
                    reward_id: self.reward.clone().reward_id,
                    reward_type: self.reward.clone().reward_type.to_string(),
                    odds: self.odds,
                    denom: None,
                    token_amount: None,
                    consumable_amount: None,
                    is_native: None,
                    item_catalog_id: None,
                    consumable_name : None
                }
            },
            RewardType::Honor { amount} => {
                RewardConfig {
                    target_chest: chest,
                    reward_name : self.reward.reward_name.clone(),
                    reward_id: self.reward.clone().reward_id,
                    reward_type: self.reward.clone().reward_type.to_string(),
                    odds: self.odds,
                    denom: None,
                    token_amount: Some(amount),
                    consumable_amount: None,
                    is_native: None,
                    item_catalog_id: None,
                    consumable_name : None
                }
            },
            RewardType::Token { denom, is_native, amount} => {
                RewardConfig {
                    target_chest: chest,
                    reward_name : self.reward.reward_name.clone(),
                    reward_id: self.reward.clone().reward_id,
                    reward_type: self.reward.clone().reward_type.to_string(),
                    odds: self.odds,
                    denom: Some(denom),
                    token_amount: Some(amount),
                    consumable_amount: None,
                    is_native: Some(is_native),
                    item_catalog_id: None,
                    consumable_name : None
                }
            },
            RewardType::Item { item_catalog_id } => {
                RewardConfig {
                    target_chest: chest,
                    reward_name : self.reward.reward_name.clone(),
                    reward_id: self.reward.clone().reward_id,
                    reward_type: self.reward.clone().reward_type.to_string(),
                    odds: self.odds,
                    denom: None,
                    token_amount: None,
                    consumable_amount: None,
                    is_native: None,
                    item_catalog_id: Some(item_catalog_id),
                    consumable_name : None
                }
            }
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, JsonSchema)]
pub struct Reward {
    pub reward_id : String,
    pub reward_name : String,
    pub reward_type : RewardType,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, JsonSchema)]
pub enum RewardType {
    Token {
        denom : String,
        amount : Uint128,
        is_native : bool
    },
    NFT {
        
    },
    Honor {
        amount : Uint128
    },
    Item {
        item_catalog_id : u32
    },
    Consumable {
        consumable_name : String,
        amount : u8
    }
}

impl RewardType {
    pub fn from_config(config : RewardConfig) -> Self {
        match config.reward_type.as_str() {
            "token" => RewardType::Token {
                denom: config.denom.unwrap(),
                amount: config.token_amount.unwrap(),
                is_native: config.is_native.unwrap(),
            },
            "item" => RewardType::Item {
                item_catalog_id: config.item_catalog_id.unwrap(),
            },
            "consumable" => RewardType::Consumable {
                consumable_name: config.consumable_name.unwrap(),
                amount: config.consumable_amount.unwrap(),
            },
            "honor" => RewardType::Honor {
                amount: config.token_amount.unwrap(),
            },
            "nft" => RewardType::NFT { },
            _ => panic!("Unknown reward type"),
        }
    }

    pub fn to_string(&self) -> String {
        match self {
            RewardType::Token { .. } => "token".to_string(),
            RewardType::Item { .. } => "item".to_string(),
            RewardType::Consumable { .. } => "consumable".to_string(),
            RewardType::Honor { .. } => "honor".to_string(),
            RewardType::NFT { .. } => "nft".to_string(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, JsonSchema)]
pub struct HuntDifficulty {
    pub easy : HuntDifficultySetting,
    pub medium : HuntDifficultySetting,
    pub hard : HuntDifficultySetting,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, JsonSchema)]
pub struct HuntDifficultySetting {
    pub experience_points : u64,
    pub trap_base_odds : u32,
    pub max_bonus : u8,
    pub max_steps : u8,
    pub bonus_tokens : Uint128,
    pub chest_reward : ChestType
}

impl HuntDifficultySetting {
    pub fn from_config(config : HuntDifficultySettingConfig) -> Self {
        HuntDifficultySetting {
            experience_points: config.experience_points,
            trap_base_odds: config.trap_base_odds,
            max_bonus : config.max_bonus,
            max_steps : config.max_steps,
            bonus_tokens: config.bonus_tokens,
            chest_reward: ChestType::from_config(config.chest_reward),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, JsonSchema)]
pub struct ConcreteChest {
    pub id : u64,
    pub seed : u64,
    pub chest_type : ChestType
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, JsonSchema)]
pub enum ChestType {
    Rare {
        key_cost : Uint128,
    },
    Epic {
        key_cost : Uint128,
    },
    Legendary {
        key_cost : Uint128,
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, JsonSchema)]
pub struct ChestKey {
    pub key_id : u64,
    pub key_type : String,
    pub seed : u64
}

impl ChestType {
    pub fn from_config(config : ChestTypeConfig) -> Self {
        match config.chest_rarity.as_str() {
            "rare" => ChestType::Rare {
                key_cost: config.key_cost,
            },
            "epic" => ChestType::Epic {
                key_cost: config.key_cost,
            },
            "legendary" => ChestType::Legendary {
                key_cost: config.key_cost,
            },
            _ => panic!("Unknown chest rarity"),
        }
    }
}

impl fmt::Display for ChestType {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
       match self {
           ChestType::Rare { .. }  => write!(f, "rare"),
           ChestType::Epic { .. } => write!(f, "epic"),
           ChestType::Legendary { .. } => write!(f, "legendary")
       }
    }
}

//IBC DATATYPES

#[cw_serde]
pub struct IbcPacketOutgoing {
    pub request_id : u128,
    pub timestamp : u64,
    pub chain_prefix : String,
    pub packet_type : PacketType
}

#[cw_serde]
pub enum PacketType {
    LockRequest { 
        user : Addr,
        token_id : String,
        collection : String,
        native_address : Option<String> //Used when the satellite comes from INJ, a destination address is needed
     },
    UnlockRequest { 
        user : Addr,
        token_id : String,
        collection : String,
        native_address : Option<String> //Used when the satellite comes from INJ, a destination address is needed
    }
}

impl fmt::Display for PacketType {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
       match self {
           PacketType::LockRequest { .. }  => write!(f, "lock_request"),
           PacketType::UnlockRequest { .. } => write!(f, "unlock_request"),
       }
    }
}

#[cw_serde]
pub enum AckMessage {
    Error {
        error : String
    },
    Success {

    }
}

#[cw_serde]
pub struct ChannelInfo {
    pub channel_id: String,
    pub finalized: bool,
    pub opened_at : u64
}