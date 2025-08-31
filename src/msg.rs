use std::collections::HashMap;

use cosmwasm_schema::{cw_serde, QueryResponses};
use cosmwasm_std::{Addr, Binary, Uint128};
use cw20::Cw20ReceiveMsg;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::datatypes::{ChestKey, ConcreteChest, ContractBank, InuHuntConfig, NftKey, InuHuntGame, TokenData};

#[cw_serde]
pub struct InstantiateMsg {
    pub fee_collector : Option<Addr>, // Address to collect fees from key purchases
    pub accepted_collections : Vec<String>,
    pub main_contract : String,
    pub local_chain_prefix : String,
    pub min_lockout_time : u64,
    pub inu_hunt_cooldown_time : u64,
    pub stuck_cooldown : u64,
    pub difficulty_setting : HuntDifficultyConfig,
    pub rewards_list : Vec<RewardConfig>,
    pub min_action_cooldown_time : u64,
    pub bonus_key_cooldown : u64,
    pub bonus_key_cost : Uint128,
}

#[cw_serde]
pub struct UpdateStatePayload {
    pub admin : Option<Addr>,
    pub fee_collector : Option<Addr>,
    pub main_contract : Option<String>,
    pub accepted_collections : Option<Vec<String>>,
    pub min_lockout_time : Option<u64>,
    pub inu_hunt_cooldown_time : Option<u64>,
    pub stuck_cooldown : Option<u64>,
    pub difficulty_setting : Option<HuntDifficultyConfig>,
    pub rewards_list : Option<Vec<RewardConfig>>,
    pub min_action_cooldown_time : Option<u64>,
    pub bonus_key_cooldown : Option<u64>,
    pub bonus_key_cost : Option<Uint128>,
}

#[cw_serde]
pub struct MigrateMsg {

}

#[cw_serde]
pub enum ExecuteMsg {
    Receive(Cw20ReceiveMsg),
    ReceiveNft(Cw721ReceiveMsg),
    UpdateState {
        state_changes : UpdateStatePayload
    },
    UnlockToken {
        collection : String,
        token_id : String
    },
    UpdateMetadata {
        operation : UpdateMetadataOperation
    },
    ActivateNekoBoost {
        collection_address : String,
        token_id : String,
    },
    DeactivateNekoBoost {
        collection_address : String,
        token_id : String,
    },
    ChangeOkamiState { //main contract callback
        collection_address : String,
        token_id : String,
        was_defeated : bool
    },
    SendOkamiToTrain {
        collection_address : String,
        token_id : String,
        train_session_id : u64
    },
    RetrieveOkamiFromTrain {
        collection_address : String,
        token_id : String,
        train_session_id : u64
    },
    StartNewHunt {
        collection : String,
        token_id : String,
        difficulty : String
    },
    CancelInuHunt {
        collection : String,
        token_id : String,
        game_id : u64
    },
    TakeAStep {
        collection : String,
        token_id : String,
        game_id : u64,
        cell_x : u8,
        cell_y : u8
    },
    BuyKey {
        key_type : String,
        quantity : u8
    },
    BuyBonusKey { },
    OpenChest {
        chest_id : u64
    },
    DepositTokenForTreasury { },
    ClaimItems {
        target_token_id : String,
        items_metadata : Vec<u32>,
    },
    WithdrawFromTrasury {
        denom : String,
        amount : Uint128,
        is_native : bool
    },
    WithdrawNftFromTrasury {
        nfts : Vec<NftKey>
    }
}

#[cw_serde]
pub enum UpdateMetadataOperation {
    Update {
        metadatas : Vec<UpdateTokenMetadataPayload>
    },
    Delete {
        metadatas : Vec<DeleteTokenMetadataPayload>
    }
}

#[cw_serde]
pub struct DeleteTokenMetadataPayload {
    pub token_collection : String,
    pub token_id : String
}

#[cw_serde]
pub struct UpdateTokenMetadataPayload {
    pub collection_archetype : String, // e.g. "shinoid", "shinoid-master"
    pub collection_address : String,
    pub token_id : String,
    pub name : String,
    pub token_family : String,
    pub description : String,
    pub token_attributes : Vec<TokenAttribute>
}

#[cw_serde]
pub struct TokenAttribute {
    pub name : String,
    pub value : i16
}

#[cw_serde]
#[derive(QueryResponses)]
pub enum QueryMsg {
    #[returns(QueryUserDataResponse)]
    GetUserData { address : Addr },
    #[returns(TokenData)]
    GetTokensData { tokens : Vec<NftKey> },
    #[returns(InuHuntGame)]
    GetInuHuntState { game_id : u64 },
    #[returns(QueryStateResponse)]
    GetState { },
    #[returns(Vec<RewardConfig>)]
    GetRewards { chest_type : String }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, JsonSchema)]
pub struct QueryUserDataResponse {
    pub locked_tokens : Vec<NftKey>, // collection address -> token_id
    pub redeemable_items : Vec<u32>, // Items that can be minted to an Honorais
    pub chest_keys : Vec<ChestKey>,
    pub redeemable_chests : Vec<ConcreteChest>,
    pub active_hunts : Vec<u64>
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, JsonSchema)]
pub struct QueryStateResponse {
    pub accepted_collections : Vec<String>,
    pub local_chain_prefix : String, //Prefix of the local chain (e.g. "orai")
    pub min_lockout_time : u64,
    pub min_action_cooldown_time : u64,
    pub inu_hunt_config : InuHuntConfig,
    pub bank : ContractBank,
    pub key_costs : HashMap<String, Uint128>
}

//CW721 MESSAGES

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, JsonSchema)]
pub enum NftReceiveMsg {
    LockNft {},
    LockNftAsPrize {}
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, JsonSchema)]
pub enum TokenReceiveMsg {
    DepositTokenForTreasury {}
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, JsonSchema)]
pub struct Cw721ReceiveMsg {
    pub sender: String,
    pub token_id: String,
    pub msg: Binary,
}

//BATTLEGROUND MESSAGES

#[cw_serde]
pub enum BattlegroundExecuteMsg {
    UpdateUserDataRemote {
        user : Addr,
        operations : Vec<Operation>
    },
    ExecuteShinoidOperation {
        user : Addr,
        contract_address : String,
        token_id : String,
        operation : ShinoidOperation
    }
}

#[cw_serde]
pub enum Operation {
    IncreaseHonorBalance {
        amount : Uint128
    },
    DecreaseHonorBalance {
        amount : Uint128
    },
    ConsumeConsumable {
        consumable_name : String,
        quantity : u16
    },
    CreditConsumable {
        consumable_name : String,
        quantity : u16
    },
    CreditExperiencePoints {
        quantity : u64
    },
    CreditItems {
        items_metadata : Vec<u32>,
        token_id : String,
        user_owner : Addr,
        seed : u32
    }
}

#[cw_serde]
pub enum ShinoidOperation {
    ActivateNekoBoost {
        apy_bonus : i16,
        luck_bonus : i16,
        yield_bonus : i16
    },
    DeactivateNekoBoost { },
    SendOkamiToTrain {
        train_session_id : u64,
        okami_name : String,
        str_bonus : i16,
        extra_yield : i16
    },
    RemoveOkamiFromTrain {
        train_session_id : u64
    }
}

//DATATYPES CONFIGS

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, JsonSchema)]
pub struct RewardConfig {
    pub target_chest : String,
    pub reward_name : String,
    pub reward_id : String,
    pub reward_type : String, //"token", "item", "consumable", "nft", "honor"
    pub odds : u16,
    pub denom : Option<String>,
    pub token_amount : Option<Uint128>,
    pub consumable_amount : Option<u8>,
    pub is_native : Option<bool>,
    pub item_catalog_id : Option<u32>,
    pub consumable_name : Option<String>
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, JsonSchema)]
pub struct HuntDifficultyConfig {
    pub easy : HuntDifficultySettingConfig,
    pub medium : HuntDifficultySettingConfig,
    pub hard : HuntDifficultySettingConfig,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, JsonSchema)]
pub struct HuntDifficultySettingConfig {
    pub experience_points : u64,
    pub trap_base_odds : u32,
    pub max_bonus : u8,
    pub max_steps : u8,
    pub bonus_tokens : Uint128,
    pub chest_reward : ChestTypeConfig
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, JsonSchema)]
pub struct ChestTypeConfig {
    pub chest_rarity : String, // e.g. "rare", "epic", "legendary"
    pub key_cost : Uint128,
}