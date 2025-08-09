use crate::datatypes::{ChannelInfo, InuHuntGame, RewardOdds, State, TokenData, TokenMetadata, UserData};
use cosmwasm_std::Addr;
use cw_storage_plus::{Item, Map};

pub const STATE_KEY: &str = "state";

pub const GAME_ID : Item<u64> = Item::new(&"game_id");
pub const CHEST_ID : Item<u64> = Item::new(&"chest_id");
pub const KEY_ID : Item<u64> = Item::new(&"key_id");
pub const STATE: Item<State> = Item::new(STATE_KEY);

pub const USERS_DATA : Map<Addr, UserData> = Map::new("users_data");
pub const METADATA_MAP: Map<(String, String), TokenMetadata> = Map::new("metadata_map"); //key is (collection, token_id)
pub const TOKENS_DATA: Map<(String, String), TokenData> = Map::new("tokens_data"); //key is (collection, token_id)
pub const TOKENS_GAME : Map<(u64, String), InuHuntGame> = Map::new("token_games"); // key is ("collection+token_id", game_id)
pub const CHEST_REWARDS : Map<String, Vec<RewardOdds>> = Map::new("chest_rewards"); 
pub const CHANNELS: Map<(String, String), ChannelInfo> = Map::new("satellite_channels");
