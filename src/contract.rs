use std::collections::HashMap;
use cosmwasm_std::{coins, ensure, from_json, to_json_binary, Addr, BankMsg, CosmosMsg, Uint128, WasmMsg};
#[cfg(not(feature = "library"))]
use cosmwasm_std::{entry_point, Binary, Deps, DepsMut, Env, MessageInfo, Response, StdResult};
use cw2::set_contract_version;
use cw20::Cw20ReceiveMsg;

use crate::{datatypes::{ChestKey, CollectionArchetype, ConcreteChest, ContractBank, HuntDifficulty, HuntDifficultySetting, InuGameState, InuHuntConfig, InuHuntGame, NftKey, Reward, RewardOdds, RewardType, State, TokenData, TokenFamily, TokenMetadata, TokenState, UserData}, helpers::{change_cell_value, combine_u64_with_addr, generate_initial_grid, get_advanced_token_key, get_cell_value, hash_two_numbers, roll_number, send_nft, send_tokens, standard_error, standard_unwrapped_error}, msg::{BattlegroundExecuteMsg, Cw721ReceiveMsg, ExecuteMsg, InstantiateMsg, MigrateMsg, NftReceiveMsg, Operation, QueryMsg, ShinoidOperation, TokenReceiveMsg, UpdateMetadataOperation, UpdateStatePayload}, queries::{get_inu_hunt_game, get_rewards, get_state, get_tokens_data, get_user_data}, state::{CHEST_ID, CHEST_REWARDS, GAME_ID, KEY_ID, METADATA_MAP, STATE, TOKENS_DATA, TOKENS_GAME, USERS_DATA}, ContractError};

// version info for migration info
const CONTRACT_NAME: &str = "crates.io:shinoids_contract";
const CONTRACT_VERSION: &str = env!("CARGO_PKG_VERSION");
const MIGRATE_VERSION: &str = "0.4.0";

#[cfg_attr(not(feature = "library"), entry_point)]
pub fn migrate(deps: DepsMut, _env: Env, _msg: MigrateMsg) -> StdResult<Response> {
    set_contract_version(deps.storage, CONTRACT_NAME, MIGRATE_VERSION)?;
    Ok(Response::default())
}

#[cfg_attr(not(feature = "library"), entry_point)]
pub fn instantiate(deps: DepsMut, _env: Env, info: MessageInfo, msg: InstantiateMsg) -> Result<Response, ContractError> {
    
    set_contract_version(deps.storage, CONTRACT_NAME, CONTRACT_VERSION)?;

    let hunt_difficulty : HuntDifficulty = HuntDifficulty {
        easy : HuntDifficultySetting::from_config(msg.difficulty_setting.easy.clone()),
        medium : HuntDifficultySetting::from_config(msg.difficulty_setting.medium.clone()),
        hard : HuntDifficultySetting::from_config(msg.difficulty_setting.hard.clone())
    };

    let mut  key_costs : HashMap<String, Uint128> = HashMap::new();

    key_costs.insert("rare".to_string(), msg.difficulty_setting.easy.chest_reward.key_cost.clone());
    key_costs.insert("epic".to_string(), msg.difficulty_setting.medium.chest_reward.key_cost.clone());
    key_costs.insert("legendary".to_string(), msg.difficulty_setting.hard.chest_reward.key_cost.clone());

    let mut chest_odds: HashMap<String, Vec<RewardOdds>> = HashMap::new();

    msg.rewards_list.iter().for_each(|config| {
        let new_reward = RewardOdds {
            reward : Reward {
                reward_id : config.reward_id.clone(),
                reward_name : config.reward_name.clone(),
                reward_type : RewardType::from_config(config.clone())
            },
            odds : config.odds.clone()
        };
        chest_odds.entry(config.clone().target_chest).or_insert_with(Vec::new).push(new_reward);
    });

    chest_odds.iter().for_each(|chest_rewards_list| {
        CHEST_REWARDS.save(deps.storage, chest_rewards_list.0.clone(), chest_rewards_list.1).unwrap();
    });

    let state = State {
        admin : info.sender.clone(),
        fee_collector : msg.fee_collector.unwrap_or(info.sender.clone()),
        accepted_collections : msg.accepted_collections,
        main_contract : msg.main_contract,
        local_chain_prefix : msg.local_chain_prefix,
        min_lockout_time : msg.min_lockout_time,
        min_action_cooldown_time : msg.min_action_cooldown_time,
        bonus_key_cooldown : msg.bonus_key_cooldown,
        bonus_key_cost : msg.bonus_key_cost,
        inu_hunt_config : InuHuntConfig { 
            inu_hunt_cooldown_time: msg.inu_hunt_cooldown_time, 
            stuck_cooldown : msg.stuck_cooldown,
            difficulty_setting: hunt_difficulty, 
        },
        bank : ContractBank {
            native_tokens : HashMap::new(),
            cw20_tokens : HashMap::new(),
            nfts : Vec::new(),
        },
        key_costs : key_costs
    };

    STATE.save(deps.storage, &state)?;
    GAME_ID.save(deps.storage, &0)?;
    KEY_ID.save(deps.storage, &0)?;
    CHEST_ID.save(deps.storage, &0)?;
    
    Ok(Response::default())
}

#[cfg_attr(not(feature = "library"), entry_point)]
pub fn execute(deps: DepsMut, _env: Env, info: MessageInfo, msg: ExecuteMsg) -> Result<Response, ContractError> {
    match msg {
        ExecuteMsg::Receive(message) => deposit_cw20_token(deps, _env, info, message),
        ExecuteMsg::ReceiveNft(message)=> handle_nft_receive(deps,_env,info,message),
        ExecuteMsg::UpdateState{state_changes} =>update_state(deps,info,state_changes),
        ExecuteMsg::UnlockToken{collection,token_id} =>unlock_nft_native(deps,_env,info,collection,token_id),
        ExecuteMsg::UpdateMetadata{operation} =>update_metadata(deps,info,operation),
        ExecuteMsg::ActivateNekoBoost{collection_address,token_id} =>activate_neko_boost(deps,info,collection_address,token_id),
        ExecuteMsg::DeactivateNekoBoost{collection_address,token_id} =>deactivate_neko_boost(deps,info,collection_address,token_id),
        ExecuteMsg::ChangeOkamiState{collection_address,token_id,was_defeated} =>handle_okami_return(deps,info,_env,collection_address,token_id,was_defeated),
        ExecuteMsg::SendOkamiToTrain{collection_address,token_id,train_session_id} =>send_okami_to_train(deps,info,_env,collection_address,token_id,train_session_id),
        ExecuteMsg::RetrieveOkamiFromTrain{collection_address,token_id,train_session_id} =>retrieve_okami_from_train(deps,info,_env,collection_address,token_id,train_session_id),
        ExecuteMsg::StartNewHunt{collection,token_id,difficulty} =>start_new_inu_hunt(deps,info,_env,collection,token_id,difficulty),
        ExecuteMsg::CancelInuHunt{collection,token_id,game_id} =>quit_inu_hunt(deps,info,_env,collection,token_id,game_id),
        ExecuteMsg::TakeAStep{collection,token_id,game_id,cell_x,cell_y} =>take_a_step(deps,info,_env,collection,token_id,game_id,cell_x,cell_y),
        ExecuteMsg::BuyKey{key_type, quantity} => buy_key(deps,info,_env,key_type, quantity),
        ExecuteMsg::BuyBonusKey { } => buy_bonus_key(deps, info, _env),
        ExecuteMsg::OpenChest { chest_id } => open_chest(deps, info, _env, chest_id),
        ExecuteMsg::DepositTokenForTreasury { } => deposit_token(deps, info),
        ExecuteMsg::ClaimItems { target_token_id, items_metadata } => claim_items(deps, info, _env, items_metadata, target_token_id),
        ExecuteMsg::WithdrawFromTrasury { denom, amount, is_native } => withdraw_token_from_treasury(deps, info, denom, amount, is_native),
        ExecuteMsg::WithdrawNftFromTrasury { nfts } => withdraw_nft_from_treasury(deps, info, nfts)
    }
}

#[cfg_attr(not(feature = "library"), entry_point)]
pub fn query(deps: Deps, _env: Env, msg: QueryMsg) -> StdResult<Binary> {
    match msg {
        QueryMsg::GetUserData { address } => to_json_binary(&get_user_data(deps, address)?),
        QueryMsg::GetState {} => to_json_binary(&get_state(deps)?),
        QueryMsg::GetInuHuntState { game_id } => to_json_binary(&get_inu_hunt_game(deps, game_id)?),
        QueryMsg::GetTokensData { tokens } => to_json_binary(&get_tokens_data(deps, tokens)?),
        QueryMsg::GetRewards { chest_type } => to_json_binary(&get_rewards(deps, chest_type)?),
    }
}

fn update_state(
    deps: DepsMut,
    info: MessageInfo,
    state_changes: UpdateStatePayload,
) -> Result<Response, ContractError> {
    // Load the current state
    let mut state: State = STATE.load(deps.storage)?;

    //Check if admin
    if state.admin != info.sender.clone() {
        return standard_error("Only admin can modify the contract settings".to_string())
    }

    //Check each field, update the state with the new version
    if let Some(admin) = state_changes.admin {
        state.admin = admin;
    }
    if let Some(fee_collector) = state_changes.fee_collector {
        state.fee_collector = fee_collector;
    }
    if let Some(accepted_collections) = state_changes.accepted_collections {
        state.accepted_collections = accepted_collections;
    }
    if let Some(main_contract) = state_changes.main_contract {
        state.main_contract = main_contract;
    }
    if let Some(min_lockout_time) = state_changes.min_lockout_time {
        state.min_lockout_time = min_lockout_time;
    }
    if let Some(inu_hunt_cooldown_time) = state_changes.inu_hunt_cooldown_time {
        state.inu_hunt_config.inu_hunt_cooldown_time = inu_hunt_cooldown_time
    }
    if let Some(min_action_cooldown_time) = state_changes.min_action_cooldown_time {
        state.min_action_cooldown_time = min_action_cooldown_time
    }
    if let Some(stuck_cooldown) = state_changes.stuck_cooldown {
        state.inu_hunt_config.stuck_cooldown = stuck_cooldown
    }
    if let Some(bonus_key_cooldown) = state_changes.bonus_key_cooldown {
        state.bonus_key_cooldown = bonus_key_cooldown
    }
    if let Some(bonus_key_cost) = state_changes.bonus_key_cost {
        state.bonus_key_cost = bonus_key_cost
    }
    if let Some(difficulty_setting) = state_changes.difficulty_setting {
        let hunt_difficulty : HuntDifficulty = HuntDifficulty {
            easy : HuntDifficultySetting::from_config(difficulty_setting.easy),
            medium : HuntDifficultySetting::from_config(difficulty_setting.medium),
            hard : HuntDifficultySetting::from_config(difficulty_setting.hard)
        };
        
        state.inu_hunt_config.difficulty_setting = hunt_difficulty
    }
    if let Some(rewards_list) = state_changes.rewards_list {
        
        for key in CHEST_REWARDS.keys(deps.storage, None, None, cosmwasm_std::Order::Ascending).collect::<Vec<StdResult<String>>>() {
            CHEST_REWARDS.remove(deps.storage, key?);
        }

        let mut chest_odds: HashMap<String, Vec<RewardOdds>> = HashMap::new();

        rewards_list.iter().for_each(|config| {
            let new_reward = RewardOdds {
                reward : Reward {
                    reward_id : config.reward_id.clone(),
                    reward_name : config.reward_name.clone(),
                    reward_type : RewardType::from_config(config.clone())
                },
                odds : config.odds.clone()
            };
            chest_odds.entry(config.clone().target_chest).or_insert_with(Vec::new).push(new_reward);
        });

        chest_odds.iter().for_each(|chest_rewards_list| {
            CHEST_REWARDS.save(deps.storage, chest_rewards_list.0.clone(), chest_rewards_list.1).unwrap();
        });
    }

    STATE.save(deps.storage, &state)?;

    Ok(
        Response::default()
        .add_attribute("action", "state changed")
    )
}


/**
 * Update the metadata of a token, if the token does not exist, it will be created.
 * If the metadata already exists, it will be updated.
 */
fn update_metadata(deps : DepsMut, info : MessageInfo, operation : UpdateMetadataOperation) -> Result<Response, ContractError> {
    //Check if admin
    let state = STATE.load(deps.storage)?;

    if state.admin != info.sender.clone() {
        return standard_error("Only admin can update the metadata".to_string())
    }

    match operation {
        UpdateMetadataOperation::Update { metadatas } => {
            
            for metadata in metadatas.clone() {
                let key = (metadata.collection_address.clone(), metadata.token_id.clone());
                
                let token_metadata = TokenMetadata {
                        name: metadata.name,
                        description: metadata.description,
                        token_family: TokenFamily::from_config(metadata.token_family.clone()).unwrap(),
                        token_attributes: HashMap::from_iter(
                            metadata.token_attributes.into_iter().map(|attr| (attr.name, attr.value))
                        ),
                        collection_archetype: CollectionArchetype::from_config(metadata.collection_archetype.clone(), metadata.collection_address.clone()).unwrap()
                };

                METADATA_MAP.save(deps.storage, key, &token_metadata)?;
            }

            Ok(Response::default()
                .add_attribute("action", "metadata updated")
                .add_attribute("count", metadatas.len().to_string())
            )
        },
        UpdateMetadataOperation::Delete { metadatas } => {
            
            for metadata in metadatas.clone() {
                METADATA_MAP.remove(deps.storage, (metadata.token_collection.clone(), metadata.token_id.clone()));
            }

            Ok(Response::default()
                .add_attribute("action", "metadata deleted")
                .add_attribute("count", metadatas.len().to_string())
            )
        }
    }
}

/**
 * Handles the lock of an accepted NFT inside the contract
 */
fn handle_nft_receive(mut deps: DepsMut, env: Env, info: MessageInfo, message : Cw721ReceiveMsg) -> Result<Response, ContractError> {
    
    let msg: NftReceiveMsg = from_json(&message.msg)?;

    let mut state = STATE.load(deps.storage)?;

    match msg {
        NftReceiveMsg::LockNft {} => {
            
            match lock_nft(&mut deps, env, message.sender.clone(), message.token_id.clone(), info.sender.clone().to_string()) {
                Ok(result) => if !result { return standard_error("Error while locking native NFT".to_string())},
                Err(err) => return standard_error(format!("Error : {}", err.to_string()))
            }

            Ok(
                Response::new()
                .add_attribute("action", "locked_nft")
                .add_attribute("user", message.sender.clone())
                .add_attribute("collection", info.sender.clone().to_string())
                .add_attribute("token_id", message.token_id.clone())
                .add_message(CosmosMsg::Wasm(WasmMsg::Execute {
                    contract_addr: state.main_contract.clone(),
                    msg: to_json_binary(
                        &(BattlegroundExecuteMsg::UpdateUserDataRemote {
                                user : Addr::unchecked(message.sender.clone()),
                                operations : Vec::new()
                        })
                    ).unwrap(),
                    funds: vec![],
                }))
            )
        },
        NftReceiveMsg::LockNftAsPrize {  } => {

            if message.sender.clone() != state.admin.to_string() {
                return standard_error("Only admin can lock NFTs as prizes".to_string())
            }

            state.bank.nfts.push(NftKey {
                collection: info.sender.clone().to_string(),
                token_id: message.token_id.clone(),
            });

            STATE.save(deps.storage, &state)?;

            Ok(
                Response::new()
                .add_attribute("action", "locked_nft_as_prize")
                .add_attribute("collection", info.sender.clone().to_string())
                .add_attribute("token_id", message.token_id.clone())
            )
        }
    }
}

/**
 * Handles the lock of an accepted NFT inside the contract, check for min lockout and ownage
 */
fn unlock_nft_native(deps: DepsMut, env: Env, info: MessageInfo, collection : String, token_id : String) -> Result<Response, ContractError> {
    
    match unlock_nft(deps, env, info.sender.clone().to_string(), token_id.clone(), collection.clone()) {
        Ok(result) => if !result { return standard_error("Error while unlocking native NFT".to_string())},
        Err(err) => return standard_error(format!("Error : {}", err.to_string()))
    }
    
    Ok(
        Response::new()
        .add_message(send_nft(collection, token_id, info.sender.clone().to_string()))
    )

}

//Generic function to unlock an NFT, used by the native and IBC handlers
pub(crate) fn unlock_nft(deps: DepsMut, env: Env, sender: String, token_id: String, collection: String) -> Result<bool, ContractError> {
    let state = STATE.load(deps.storage)?;
    let token_key = (collection.clone(), token_id.clone());
    let sender_addr = Addr::unchecked(sender);

    let token_data = match TOKENS_DATA.may_load(deps.storage, token_key.clone()) {
        Ok(Some(token)) => token,
        Ok(None) => return Err(ContractError::Std(standard_unwrapped_error(format!("Token not found for collection {} and token_id {}", collection.clone(), token_id.clone())))),
        Err(e) => return Err(ContractError::Std(standard_unwrapped_error(e.to_string())))
    };

    ensure!(token_data.state.to_string() == TokenState::Idle.to_string(), standard_unwrapped_error("Token is not in idle state".to_string()));
    ensure!(token_data.owner == sender_addr.clone(), standard_unwrapped_error("You don't own the token".to_string()));
    ensure!(token_data.locked_at + state.min_lockout_time < env.block.time.seconds(), standard_unwrapped_error("Lock-up period is yet to expire".to_string()));

    let mut user_data = USERS_DATA.load(deps.storage, sender_addr.clone())?;

    user_data.locked_tokens.get_mut(&collection)
                .unwrap()
                .retain(|token| *token != token_id.clone());
    
    TOKENS_DATA.remove(deps.storage, token_key.clone());
    USERS_DATA.save(deps.storage, sender_addr.clone(), &user_data)?;

    Ok(true)
}
    
/**
 * Virtually lock one NFT coming from the native chain or from a satellite chain through IBC.
 * The lock must also create an account on the Battleground contract if it does not exist already.
 * The metadata of the token must be already pre-loaded in the contract.
 */
pub(crate) fn lock_nft(deps: &mut DepsMut, env : Env, sender : String, token_id : String, collection : String) -> Result<bool, ContractError> {

    let sender_address = Addr::unchecked(sender.clone());
    let token_key = (collection.clone(), token_id.clone());
    let state: State = STATE.load(deps.storage)?;

    ensure!(state.accepted_collections.contains(&collection), standard_unwrapped_error("Collection not accepted".to_string()));
    ensure!(METADATA_MAP.has(deps.storage, token_key.clone()), standard_unwrapped_error("Token metadata not found".to_string()));

    //Could happen if the lock is virtual through IBC
    ensure!(TOKENS_DATA.may_load(deps.storage, token_key.clone()).is_ok_and(|res| res.is_none()), standard_unwrapped_error("Token is already locked".to_string()));

    let mut user_data = match USERS_DATA.may_load(deps.storage, sender_address.clone()) {
        Ok(Some(data)) => data,
        Ok(None) => UserData {
            address: sender_address.clone(),
            redeemable_items: Vec::new(),
            redeemable_chests : Vec::new(),
            locked_tokens: HashMap::new(),
            chest_keys : Vec::new(),
            active_hunts : Vec::new(),
            last_bonus_key_purchase : 0
        },
        Err(err) => return Err(ContractError::Std(standard_unwrapped_error(format!("Couldn't lock the token : {}", err.to_string()))))
    };

    if let Some(collection_token) = user_data.locked_tokens.get_mut(&collection) {
        collection_token.push(token_id.clone());
    } else {
        user_data.locked_tokens.insert(collection.clone(), vec![token_id.clone()]);
    }

    let mut token_data = match TOKENS_DATA.may_load(deps.storage, token_key.clone()) {
        Ok(Some(data)) => data,
        Ok(None) => TokenData {
            collection : collection.clone(),
            token_id : token_id.clone(),
            owner: sender_address.clone(),
            state : TokenState::Idle,
            current_train_session: None,
            last_hunt_game_id : None,
            locked_at: 0,
            cooldown_from: 0,
        },
        Err(err) => return Err(ContractError::Std(standard_unwrapped_error(format!("Couldn't lock the token : {}", err.to_string()))))
    };

    token_data.owner = sender_address.clone();
    token_data.locked_at = env.block.time.seconds();

    TOKENS_DATA.save(deps.storage, token_key, &token_data)?;
    USERS_DATA.save(deps.storage, sender_address, &user_data)?;

    Ok(true)
}

//SHINOID SPECIFIC FUNCTIONS
fn start_new_inu_hunt(deps : DepsMut, info : MessageInfo, env : Env, collection : String, token_id : String, difficulty : String) -> Result<Response, ContractError> {
    let state = STATE.load(deps.storage)?;

    let token_key = (collection.clone(), token_id.clone());
    
    let mut token_data = match TOKENS_DATA.may_load(deps.storage, token_key.clone()) {
        Ok(Some(token)) => token,
        Ok(None) => return Err(ContractError::Std(standard_unwrapped_error(format!("Token not found for collection {} and token_id {}", collection.clone(), token_id.clone())))),
        Err(e) => return Err(ContractError::Std(standard_unwrapped_error(e.to_string())))
    };

    ensure!(token_data.state.to_string() == TokenState::Idle.to_string(), standard_unwrapped_error("Token is not in idle state".to_string()));
    ensure!(token_data.cooldown_from + state.inu_hunt_config.inu_hunt_cooldown_time < env.block.time.seconds(), 
        standard_unwrapped_error(format!("Token is in cooldown state, wait {} seconds", env.block.time.seconds() - state.inu_hunt_config.inu_hunt_cooldown_time - token_data.cooldown_from))
    );
    ensure!(token_data.owner == info.sender.clone(), standard_unwrapped_error("You don't own the token".to_string()));

    let metadata = match METADATA_MAP.may_load(deps.storage, token_key.clone()) {
        Ok(Some(metadata)) => metadata,
        Ok(None) => return Err(ContractError::Std(standard_unwrapped_error(format!("Metadata not found for collection {} and token_id {}", collection.clone(), token_id.clone())))),
        Err(e) => return Err(ContractError::Std(standard_unwrapped_error(e.to_string())))
    };

    ensure!(metadata.collection_archetype.to_string() == "shinoid".to_string() || 
            metadata.collection_archetype.to_string() == "shinoid_master".to_string(), 
        standard_unwrapped_error("Token is not a Shinoid".to_string()));

    ensure!(metadata.token_family.to_string() == TokenFamily::Inu.to_string(), standard_unwrapped_error("Token is not an Inu".to_string()));

    let mut user_data : UserData  = USERS_DATA.load(deps.storage, info.sender.clone())?;

    //Execute logic here
    let difficulty_setting = if difficulty == "easy" { state.inu_hunt_config.difficulty_setting.easy } 
                                            else if difficulty == "medium" { state.inu_hunt_config.difficulty_setting.medium } 
                                            else { state.inu_hunt_config.difficulty_setting.hard};

    let initial_state = generate_initial_grid(env.block.time.seconds() as u32, difficulty_setting.max_bonus);

    let game_id = GAME_ID.load(deps.storage)? + 1;

    let inu_game : InuHuntGame = InuHuntGame {
        game_id : game_id.clone(),
        user : info.sender.clone(),
        token_collection : collection.clone(),
        token_id : token_id.clone(),
        difficulty_level : difficulty,
        difficulty : difficulty_setting.clone(),
        board_state : initial_state.0,
        current_player_position : initial_state.1,
        remaining_steps : difficulty_setting.max_steps,
        game_state : InuGameState::Ongoing,
        seed : combine_u64_with_addr(env.block.time.seconds(), &info.sender.clone()),
        stuck_at : 0
    };

    user_data.active_hunts.push(game_id);

    let game_token_key = (game_id.clone(), get_advanced_token_key(collection.clone(), token_id.clone()));

    token_data.state = TokenState::Unavailable;
    token_data.last_hunt_game_id = Some(game_id.clone());

    TOKENS_GAME.save(deps.storage, game_token_key.clone(), &inu_game)?;
    TOKENS_DATA.save(deps.storage, token_key.clone(), &token_data)?;
    USERS_DATA.save(deps.storage, info.sender.clone(), &user_data)?;
    GAME_ID.save(deps.storage, &game_id)?;

    Ok(
        Response::new()
        .add_attribute("action", "inu hunt started")
        .add_attribute("game_id", format!("{}", game_id))
        .add_attribute("token_collection", collection.clone())
        .add_attribute("token_id", token_id.clone())
    )
}

fn quit_inu_hunt(deps : DepsMut, info : MessageInfo, env : Env, collection : String, token_id : String, game_id : u64) -> Result<Response, ContractError> {
    let game_token_key = (game_id, get_advanced_token_key(collection.clone(), token_id.clone()));
    let token_key = (collection.clone(), token_id.clone());

    let mut user_data : UserData = USERS_DATA.load(deps.storage, info.sender.clone())?;

    let mut inu_game = match TOKENS_GAME.may_load(deps.storage, game_token_key.clone()) {
        Ok(Some(game)) => game,
        Ok(None) => return standard_error(format!("Token collection {} and token_id {} : has no games", collection.clone(), token_id.clone())),
        Err(e) => return standard_error(e.to_string())
    };

    if inu_game.game_state.to_string() == "finished" {
        return standard_error("Game is already finished".to_string())
    }

    if inu_game.user != info.sender.clone() {
        return standard_error("The user is not the owner of the game".to_string())
    }

    inu_game.game_state = InuGameState::Finished;

    let mut token_data = match TOKENS_DATA.may_load(deps.storage, token_key.clone()) {
        Ok(Some(token)) => token,
        Ok(None) => return Err(ContractError::Std(standard_unwrapped_error(format!("Token not found for collection {} and token_id {}", collection.clone(), token_id.clone())))),
        Err(e) => return Err(ContractError::Std(standard_unwrapped_error(e.to_string())))
    };

    token_data.state = TokenState::Idle;
    token_data.cooldown_from = env.block.time.seconds();

    user_data.active_hunts.retain_mut(|x| *x == game_id);

    USERS_DATA.save(deps.storage, info.sender.clone(), &user_data)?;
    TOKENS_DATA.save(deps.storage, token_key.clone(), &token_data)?;
    TOKENS_GAME.save(deps.storage, game_token_key.clone(), &inu_game)?;

    Ok(
        Response::new()
        .add_attribute("action", "inu hunt canceled")
    )
}

fn take_a_step(deps : DepsMut, info : MessageInfo, env : Env, collection : String, token_id : String, game_id : u64, cell_x : u8, cell_y : u8) -> Result<Response, ContractError> {
    
    let state : State = STATE.load(deps.storage)?;
    let game_token_key = (game_id.clone(), get_advanced_token_key(collection.clone(), token_id.clone()));

    let mut inu_game : InuHuntGame = match TOKENS_GAME.may_load(deps.storage, game_token_key.clone()) {
        Ok(Some(game)) => game,
        Ok(None) => return standard_error(format!("Token collection {} and token_id {} : has no games", collection.clone(), token_id.clone())),
        Err(e) => return standard_error(e.to_string())
    };

    let token_key = (collection.clone(), token_id.clone());
    let mut token_data = match TOKENS_DATA.may_load(deps.storage, token_key.clone()) {
        Ok(Some(token)) => token,
        Ok(None) => return Err(ContractError::Std(standard_unwrapped_error(format!("Token not found for collection {} and token_id {}", collection.clone(), token_id.clone())))),
        Err(e) => return Err(ContractError::Std(standard_unwrapped_error(e.to_string())))
    };

    ensure!(token_data.owner == info.sender.clone(), standard_unwrapped_error("You don't own the token".to_string()));

    if inu_game.game_state.to_string() == "finished" {
        return standard_error("Game is already finished.".to_string())
    }

    if inu_game.user != info.sender.clone() {
        return standard_error("The user is not the owner of the game.".to_string())
    }

    if inu_game.remaining_steps == 0 {
        return standard_error("You are out of steps.".to_string())
    }

    if inu_game.stuck_at + state.inu_hunt_config.stuck_cooldown > env.block.time.seconds() {
        return standard_error("Your Shinoid is still stuck.".to_string())
    }

    let player_x = inu_game.current_player_position.0;
    let player_y = inu_game.current_player_position.1;
    

    if cell_x == player_x && cell_y == player_y {
        return standard_error("Cannot take a void step, you must chose a different position from where you are.".to_string())
    }

    let dx = player_x.abs_diff(cell_x);
    let dy = player_y.abs_diff(cell_y);

    if dx + dy != 1 {
        return standard_error("invalid move".to_string());
    }

    let new_cell_value = match get_cell_value(inu_game.board_state, cell_x, cell_y) {
        Some(value) => value,
        None => return standard_error("Invalid step".to_string())
    };

    if new_cell_value == 3 {
        return standard_error("You cannot visit a cell with a discovered trap".to_string())
    }

    let mut user_data : UserData = USERS_DATA.load(deps.storage, inu_game.user.clone())?;

    let mut global_seed = hash_two_numbers((cell_x + cell_y) as u64, hash_two_numbers(inu_game.seed, env.block.time.seconds()));

    let mut status : String;
    let mut reward : String;
    let mut messages : Vec<CosmosMsg> = Vec::new();
    
    if inu_game.game_state.to_string() == "stuck".to_string() {
        inu_game.game_state = InuGameState::Ongoing;
    }

    if new_cell_value == 1 { //CHEST REWARD

        let chest_id = CHEST_ID.load(deps.storage)? + 1 ;
        
        let concrete_chest = ConcreteChest { 
            id : chest_id.clone() , 
            seed : global_seed.clone(),
            chest_type : inu_game.difficulty.chest_reward.clone()
        };

        inu_game.game_state = InuGameState::Finished;
        token_data.state = TokenState::Idle;

        user_data.redeemable_chests.push(concrete_chest.clone());
        user_data.active_hunts.retain_mut(|x| *x == game_id);

        status = "game_completed".to_string();
        reward = format!("{} chest", concrete_chest.chest_type.to_string());

        messages.push(CosmosMsg::Wasm(WasmMsg::Execute {
            contract_addr: state.main_contract.clone(),
            msg: to_json_binary(
                &(BattlegroundExecuteMsg::UpdateUserDataRemote { 
                    user: info.sender.clone(), 
                    operations: vec![
                        Operation::CreditExperiencePoints { quantity: inu_game.difficulty.experience_points },
                    ] 
                })
            ).unwrap(),
            funds: vec![],
        }));

        CHEST_ID.save(deps.storage, &chest_id)?;

    } else if new_cell_value == 2 { //HONOR REWARD

        let honor_to_receive = inu_game.difficulty.bonus_tokens;

        inu_game.remaining_steps = inu_game.remaining_steps.saturating_sub(1);

        status = "game_ongoing".to_string();
        reward = format!("{} $HONOR", honor_to_receive.to_string());
        messages.push(CosmosMsg::Wasm(WasmMsg::Execute {
            contract_addr: state.main_contract.clone(),
            msg: to_json_binary(
                &(BattlegroundExecuteMsg::UpdateUserDataRemote { 
                    user: info.sender.clone(), 
                    operations: vec![
                        Operation::IncreaseHonorBalance {
                            amount : honor_to_receive.clone()
                        }
                    ] 
                })
            ).unwrap(),
            funds: vec![],
        }));

    } else if new_cell_value == 0 {
        //Free cell, might contain a trap
        let metadata = match METADATA_MAP.may_load(deps.storage, (collection.clone(), token_id.clone())) {
            Ok(Some(metadata)) => metadata,
            Ok(None) => return Err(ContractError::Std(standard_unwrapped_error(format!("Metadata not found for collection {} and token_id {}", collection.clone(), token_id.clone())))),
            Err(e) => return Err(ContractError::Std(standard_unwrapped_error(e.to_string())))
        };

        let luck_bonus = metadata.token_attributes.get("luck_bonus").cloned().unwrap_or(0) as u32;

        //Roll if user gets a trap, odds are from 1 to 10000, which is 0.01% to 100%
        //Luck decrease the chance of getting stuck, 5% less than base odds for each points
        //EX: base_odds = 2000 and luck = 3 => 2000 - (2000*3*5/100)
        let trap_odds = inu_game.difficulty.trap_base_odds - (inu_game.difficulty.trap_base_odds * luck_bonus * 5 / 100);

        if roll_number(&mut (global_seed as u32), 10000) <= trap_odds {
            
            //Get stuck
            inu_game.stuck_at = env.block.time.seconds();
            inu_game.remaining_steps = inu_game.remaining_steps.saturating_sub(2);
            inu_game.board_state = match change_cell_value(inu_game.board_state, cell_x, cell_y, 3) {
                Some(new_board) => new_board,
                None => return standard_error("Error".to_string())
            };
            inu_game.game_state = InuGameState::Stuck;
            status = "shinoid_stuck".to_string();
            
        } else {
            inu_game.remaining_steps = inu_game.remaining_steps.saturating_sub(1);
            inu_game.board_state = match change_cell_value(inu_game.board_state, cell_x, cell_y, 4) {
                Some(new_board) => new_board,
                None => return standard_error("Error".to_string())
            };
            status = "game_ongoing".to_string();
        }

        reward = "none".to_string();

    } else {
        inu_game.remaining_steps = inu_game.remaining_steps.saturating_sub(1);
        status = "game_ongoing".to_string();
        reward = "none".to_string();
    }

    if inu_game.remaining_steps == 0 {
        inu_game.game_state = InuGameState::Finished;
        token_data.state = TokenState::Idle;
        user_data.active_hunts.retain_mut(|x| *x == game_id);
    }

    inu_game.current_player_position = (cell_x, cell_y);
    
    TOKENS_GAME.save(deps.storage, game_token_key.clone(), &inu_game)?;
    USERS_DATA.save(deps.storage, info.sender.clone(), &user_data)?;
    TOKENS_DATA.save(deps.storage, token_key.clone(), &token_data)?;

    Ok(
        Response::new()
        .add_attribute("action", "took a step")
        .add_attribute("coordinates", format!("{}x - {}y", cell_x.clone(), cell_y.clone()))
        .add_attribute("status", status)
        .add_attribute("reward", reward)
        .add_messages(messages)
    )
}

fn send_okami_to_train(deps : DepsMut, info : MessageInfo, env : Env, collection : String, token_id : String, train_session_id : u64) -> Result<Response, ContractError> {
    let state = STATE.load(deps.storage)?;

    let token_key = (collection.clone(), token_id.clone());
    let mut token_data = match TOKENS_DATA.may_load(deps.storage, token_key.clone()) {
        Ok(Some(token)) => token,
        Ok(None) => return Err(ContractError::Std(standard_unwrapped_error(format!("Token not found for collection {} and token_id {}", collection.clone(), token_id.clone())))),
        Err(e) => return Err(ContractError::Std(standard_unwrapped_error(e.to_string())))
    };

    ensure!(token_data.state.to_string() == TokenState::Idle.to_string(), standard_unwrapped_error("Token is not in idle state".to_string()));
    ensure!(token_data.cooldown_from + state.min_action_cooldown_time < env.block.time.seconds(), 
        standard_unwrapped_error(format!("Token is in cooldown state, wait {} seconds", env.block.time.seconds() - state.min_action_cooldown_time - token_data.cooldown_from))
    );
    ensure!(token_data.owner == info.sender.clone(), standard_unwrapped_error("You don't own the token".to_string()));

    let metadata = match METADATA_MAP.may_load(deps.storage, token_key.clone()) {
        Ok(Some(metadata)) => metadata,
        Ok(None) => return Err(ContractError::Std(standard_unwrapped_error(format!("Metadata not found for collection {} and token_id {}", collection.clone(), token_id.clone())))),
        Err(e) => return Err(ContractError::Std(standard_unwrapped_error(e.to_string())))
    };

    ensure!(metadata.collection_archetype.to_string() == "shinoid".to_string() || 
            metadata.collection_archetype.to_string() == "shinoid_master".to_string(), 
        standard_unwrapped_error("Token is not a Shinoid".to_string()));

    ensure!(metadata.token_family.to_string() == TokenFamily::Okami.to_string(), standard_unwrapped_error("Token is not an Okami".to_string()));

    token_data.state = TokenState::Unavailable;
    token_data.current_train_session = Some(train_session_id);

    TOKENS_DATA.save(deps.storage, token_key.clone(), &token_data)?;
    
    let payload : ShinoidOperation = ShinoidOperation::SendOkamiToTrain { 
        train_session_id: train_session_id, 
        okami_name: metadata.name.clone(), 
        str_bonus: metadata.token_attributes.get("str_bonus").cloned().unwrap_or(0), 
        extra_yield: metadata.token_attributes.get("extra_yield").cloned().unwrap_or(0)
    };

    Ok(
        Response::new()
            .add_attribute("action", "send_okami_to_train")
            .add_message(CosmosMsg::Wasm(WasmMsg::Execute {
                    contract_addr: state.main_contract.clone(),
                    msg: to_json_binary(
                        &(BattlegroundExecuteMsg::ExecuteShinoidOperation {
                                operation: payload,
                                contract_address: collection.clone(),
                                token_id: token_id.clone(),
                                user: info.sender.clone()
                        })
                    ).unwrap(),
                    funds: vec![],
                }))
    )
}

fn retrieve_okami_from_train(deps : DepsMut, info : MessageInfo, env : Env, collection : String, token_id : String, train_session_id : u64) -> Result<Response, ContractError> {

    let state = STATE.load(deps.storage)?;

    let token_key = (collection.clone(), token_id.clone());
    let mut token_data = match TOKENS_DATA.may_load(deps.storage, token_key.clone()) {
        Ok(Some(token)) => token,
        Ok(None) => return Err(ContractError::Std(standard_unwrapped_error(format!("Token not found for collection {} and token_id {}", collection.clone(), token_id.clone())))),
        Err(e) => return Err(ContractError::Std(standard_unwrapped_error(e.to_string())))
    };

    ensure!(token_data.state.to_string() == TokenState::Unavailable.to_string(), standard_unwrapped_error("Token is not in an Unavailable state".to_string()));
    ensure!(token_data.owner == info.sender.clone(), standard_unwrapped_error("You don't own the token".to_string()));
    ensure!(token_data.current_train_session.is_some_and(|x| x == train_session_id), standard_unwrapped_error("Token is not in the specified train session".to_string()));

    token_data.state = TokenState::Idle;
    token_data.current_train_session = None;
    token_data.cooldown_from = env.block.time.seconds();

    TOKENS_DATA.save(deps.storage, token_key.clone(), &token_data)?;
    
    let payload : ShinoidOperation = ShinoidOperation::RemoveOkamiFromTrain { train_session_id: train_session_id.clone() };

    Ok(
        Response::new()
            .add_attribute("action", "retrieve_okami_from_train")
            .add_message(CosmosMsg::Wasm(WasmMsg::Execute {
                    contract_addr: state.main_contract.clone(),
                    msg: to_json_binary(
                        &(BattlegroundExecuteMsg::ExecuteShinoidOperation {
                                operation: payload,
                                contract_address: collection.clone(),
                                token_id: token_id.clone(),
                                user: info.sender.clone()
                        })
                    ).unwrap(),
                    funds: vec![],
                }))
    )
}

fn handle_okami_return(deps : DepsMut, info : MessageInfo, env : Env, collection : String, token_id : String, was_defeated : bool) -> Result<Response, ContractError> {
    let state = STATE.load(deps.storage)?;

    ensure!(info.sender.clone().to_string() == state.main_contract, standard_unwrapped_error("Only the main contract can call this function".to_string()));

    let token_key = (collection.clone(), token_id.clone());
    let mut token_data = match TOKENS_DATA.may_load(deps.storage, token_key.clone()) {
        Ok(Some(token)) => token,
        Ok(None) => return Err(ContractError::Std(standard_unwrapped_error(format!("Token not found for collection {} and token_id {}", collection.clone(), token_id.clone())))),
        Err(e) => return Err(ContractError::Std(standard_unwrapped_error(e.to_string())))
    };

    if token_data.state.to_string() != TokenState::Unavailable.to_string() {
        return Err(ContractError::Std(standard_unwrapped_error("Token is not in unavailable state, couldn't have returned".to_string())));
    }

    if was_defeated {
        token_data.cooldown_from = env.block.time.seconds();
    }

    token_data.state = TokenState::Idle;

    TOKENS_DATA.save(deps.storage, token_key.clone(), &token_data)?;

    Ok(Response::new()
        .add_attribute("action", "handle_okami_return")
        .add_attribute("was_defeated", if was_defeated { "true" } else { "false" })
    )
}

fn activate_neko_boost(deps : DepsMut, info : MessageInfo, collection : String, token_id : String) -> Result<Response, ContractError> {
    let state = STATE.load(deps.storage)?;

    let token_key = (collection.clone(), token_id.clone());
    let mut token_data = match TOKENS_DATA.may_load(deps.storage, token_key.clone()) {
        Ok(Some(token)) => token,
        Ok(None) => return Err(ContractError::Std(standard_unwrapped_error(format!("Token not found for collection {} and token_id {}", collection.clone(), token_id.clone())))),
        Err(e) => return Err(ContractError::Std(standard_unwrapped_error(e.to_string())))
    };

    ensure!(token_data.state.to_string() == TokenState::Idle.to_string(), standard_unwrapped_error("Token is not in idle state".to_string()));
    ensure!(token_data.owner == info.sender.clone(), standard_unwrapped_error("You don't own the token".to_string()));

    let metadata = match METADATA_MAP.may_load(deps.storage, token_key.clone()) {
        Ok(Some(metadata)) => metadata,
        Ok(None) => return Err(ContractError::Std(standard_unwrapped_error(format!("Metadata not found for collection {} and token_id {}", collection.clone(), token_id.clone())))),
        Err(e) => return Err(ContractError::Std(standard_unwrapped_error(e.to_string())))
    };

    ensure!(metadata.collection_archetype.to_string() == "shinoid".to_string() || 
            metadata.collection_archetype.to_string() == "shinoid_master".to_string(), 
        standard_unwrapped_error("Token is not a Shinoid".to_string()));

    ensure!(metadata.token_family.to_string() == TokenFamily::Neko.to_string(), standard_unwrapped_error("Token is not a Neko".to_string()));

    token_data.state = TokenState::Unavailable;

    TOKENS_DATA.save(deps.storage, token_key.clone(), &token_data)?;

    let payload : ShinoidOperation = ShinoidOperation::ActivateNekoBoost { 
        apy_bonus: metadata.token_attributes.get("apy_bonus").cloned().unwrap_or(0), 
        luck_bonus: metadata.token_attributes.get("luck_bonus").cloned().unwrap_or(0), 
        yield_bonus: metadata.token_attributes.get("yield_bonus").cloned().unwrap_or(0), 
    };

    Ok(
        Response::new()
        .add_attribute("action", "activate_neko_boost")
        .add_message(CosmosMsg::Wasm(WasmMsg::Execute {
                    contract_addr: state.main_contract.clone(),
                    msg: to_json_binary(
                        &(BattlegroundExecuteMsg::ExecuteShinoidOperation {
                                operation: payload,
                                contract_address: collection.clone(),
                                token_id: token_id.clone(),
                                user: info.sender.clone()
                        })
                    ).unwrap(),
                    funds: vec![],
                }))
    )
}

fn deactivate_neko_boost(deps : DepsMut, info : MessageInfo, collection : String, token_id : String) -> Result<Response, ContractError> {
    let state = STATE.load(deps.storage)?;

    let token_key = (collection.clone(), token_id.clone());
    let mut token_data = match TOKENS_DATA.may_load(deps.storage, token_key.clone()) {
        Ok(Some(token)) => token,
        Ok(None) => return Err(ContractError::Std(standard_unwrapped_error(format!("Token not found for collection {} and token_id {}", collection.clone(), token_id.clone())))),
        Err(e) => return Err(ContractError::Std(standard_unwrapped_error(e.to_string())))
    };

    ensure!(token_data.state.to_string() == TokenState::Unavailable.to_string(), standard_unwrapped_error("Token is not in unavailable state".to_string()));
    ensure!(token_data.owner == info.sender.clone(), standard_unwrapped_error("You don't own the token".to_string()));

    let metadata = match METADATA_MAP.may_load(deps.storage, token_key.clone()) {
        Ok(Some(metadata)) => metadata,
        Ok(None) => return Err(ContractError::Std(standard_unwrapped_error(format!("Metadata not found for collection {} and token_id {}", collection.clone(), token_id.clone())))),
        Err(e) => return Err(ContractError::Std(standard_unwrapped_error(e.to_string())))
    };

    ensure!(metadata.collection_archetype.to_string() == "shinoid".to_string() || 
            metadata.collection_archetype.to_string() == "shinoid_master".to_string(), 
        standard_unwrapped_error("Token is not a Shinoid".to_string()));

    ensure!(metadata.token_family.to_string() == TokenFamily::Neko.to_string(), standard_unwrapped_error("Token is not a Neko".to_string()));

    token_data.state = TokenState::Idle;

    TOKENS_DATA.save(deps.storage, token_key.clone(), &token_data)?;

    Ok(
        Response::new()
        .add_attribute("action", "deactivate_neko_boost")
        .add_message(CosmosMsg::Wasm(WasmMsg::Execute {
                    contract_addr: state.main_contract.clone(),
                    msg: to_json_binary(
                        &(BattlegroundExecuteMsg::ExecuteShinoidOperation {
                                operation: ShinoidOperation::DeactivateNekoBoost {  },
                                contract_address: collection.clone(),
                                token_id: token_id.clone(),
                                user: info.sender.clone()
                        })
                    ).unwrap(),
                    funds: vec![],
                }))
    )
}

// GENERIC CONTRACT FUNCTIONS

fn open_chest(deps : DepsMut, info : MessageInfo, _env : Env, chest_id : u64) -> Result<Response, ContractError> {
    
    let state = STATE.load(deps.storage)?;

    let mut user_data = match USERS_DATA.may_load(deps.storage, info.sender.clone()) {
        Ok(Some(user)) => user,
        Ok(None) => return standard_error("user does not exist".to_string()),
        Err(e) => return standard_error(e.to_string())
    };

    let chest = match user_data.redeemable_chests.iter().find(|c| c.id == chest_id) {
        Some(c) => c.clone(),
        None => return standard_error(format!("Chest with id {} not found in user's redeemable chests", chest_id))
    };

    let chest_key = match user_data.chest_keys.iter().find(|key| key.key_type == chest.chest_type.clone().to_string()) {
        Some(c) => c.clone(),
        None => return standard_error(format!("You don't own the key to open this chest, a {} key is required", chest.chest_type.clone().to_string()))
    };

    let mut final_seed = combine_u64_with_addr(chest.seed.clone(), &info.sender.clone());
    final_seed = hash_two_numbers(final_seed, chest_key.seed);

    let rewards = match CHEST_REWARDS.may_load(deps.storage, chest.chest_type.clone().to_string()) {
        Ok(Some(rewards)) => rewards,
        Ok(None) => return standard_error(format!("Chest type {} not found in the contract", chest.chest_type)),
        Err(e) => return standard_error(e.to_string())
    };

    let max_roll = rewards.iter().map(|r| r.odds).sum::<u16>();

    let mut cumulative_chance = 0;
    let mut rolled_item = None;

    for item in rewards {
        cumulative_chance += item.odds;
        if roll_number(&mut (final_seed as u32), max_roll as u32) as u16 <= cumulative_chance {
            rolled_item = Some(item);
            break;
        }
    }

    let mut prize_details = "No prize rolled".to_string();
    let mut messages : Vec<CosmosMsg> = Vec::new();

    if let Some(rolled_item) = rolled_item.clone() {
        //Dispatch the reward to the user
        match rolled_item.reward.reward_type {
            RewardType::Token { denom, amount, is_native } => {
                if is_native {

                    if state.bank.native_tokens.get(&denom).cloned().unwrap_or(Uint128::zero()) < amount {
                        return standard_error(format!("Not enough {} in the contract bank to send to user", denom));
                    }

                    messages.push(CosmosMsg::Bank(BankMsg::Send {
                        to_address: info.sender.clone().to_string(),
                        amount: coins(amount.into(), denom.clone()),
                    }));

                } else {

                    if state.bank.cw20_tokens.get(&denom).cloned().unwrap_or(Uint128::zero()) < amount {
                        return standard_error(format!("Not enough {} in the contract bank to send to user", denom));
                    }

                    messages.push(send_tokens(amount.clone(), info.sender.clone().to_string(), denom.clone()))

                }
                prize_details = format!("Token {} with amount {} found", denom, amount);
            }, //Send immediately
            RewardType::NFT { } => {

                if !state.bank.nfts.is_empty() {
                    return standard_error("No NFT found in the contract bank".to_string());
                }

                let nft_roll = roll_number(&mut (final_seed as u32), state.bank.nfts.len() as u32) as usize;
                let nft_prize = state.bank.nfts[nft_roll].clone();

                messages.push(send_nft(nft_prize.collection.clone(), nft_prize.token_id.clone(), info.sender.clone().to_string()));
                prize_details = format!("{};{}", nft_prize.collection, nft_prize.token_id);
                
            }, //Send immediately
            RewardType::Honor { amount } => {
                messages.push(CosmosMsg::Wasm(WasmMsg::Execute {
                    contract_addr: state.main_contract.clone(),
                    msg: to_json_binary(
                        &(BattlegroundExecuteMsg::UpdateUserDataRemote { 
                            user: info.sender.clone(), 
                            operations: vec![
                                Operation::IncreaseHonorBalance {
                                    amount : amount.clone()
                                }
                            ] 
                        })
                    ).unwrap(),
                    funds: vec![],
                }));
                prize_details = format!("$HONOR with amount {} found", amount);
            }, //Credit immediately
            RewardType::Item { item_catalog_id } => {
                user_data.redeemable_items.push(item_catalog_id);
                prize_details = format!("Item with catalog id {} found", item_catalog_id);
            },
            RewardType::Consumable { consumable_name, amount } => {
                messages.push(CosmosMsg::Wasm(WasmMsg::Execute {
                    contract_addr: state.main_contract.clone(),
                    msg: to_json_binary(
                        &(BattlegroundExecuteMsg::UpdateUserDataRemote { 
                            user: info.sender.clone(), 
                            operations: vec![
                                Operation::CreditConsumable { consumable_name: consumable_name.clone(), quantity: amount as u16 }
                            ] 
                        })
                    ).unwrap(),
                    funds: vec![],
                }));
                prize_details = format!("Consumable {} with amount {} found", consumable_name, amount);
            } //Credit immediately
        };
        
    } else {
        return standard_error("No item was rolled, this should not happen".to_string());
    }

    user_data.chest_keys.retain(|key| key.key_id != chest_key.key_id);
    user_data.redeemable_chests.retain(|c| c.id != chest_id);

    USERS_DATA.save(deps.storage, info.sender.clone(), &user_data)?;

    Ok(Response::new()
        .add_attribute("action", "open_chest")
        .add_attribute("chest_id", chest_id.to_string())
        .add_attribute("prize_id", rolled_item.unwrap().reward.reward_id.clone())
        .add_attribute("prize_details", prize_details.to_string())
        .add_messages(messages)
    )
}

fn buy_key(deps : DepsMut, info : MessageInfo, env : Env, key_type : String, quantity : u8) -> Result<Response, ContractError> {

    let state = STATE.load(deps.storage)?;

    let mut user_data = match USERS_DATA.may_load(deps.storage, info.sender.clone()) {
        Ok(Some(user)) => user,
        Ok(None) => return standard_error("user does not exist".to_string()),
        Err(e) => return standard_error(e.to_string())
    };

    if info.funds.len() != 1 {
        return standard_error("Invalid sent funds".to_string())
    }

    let sent_funds = info.funds[0].clone();

    let key_cost = match state.key_costs.get(&key_type) {
        Some(cost) => cost,
        None => return standard_error("Key type is not valid, only 'rare', 'epic' and 'legendary' are accepted".to_string())
    };

    if sent_funds.denom != "orai" {
        return standard_error("Only ORAI is accepted".to_string());
    }

    let total_cost = key_cost.saturating_mul(Uint128::from(quantity as u128));

    if sent_funds.amount != total_cost {
        return standard_error(format!("Invalid amount sent, sent {} need {}", sent_funds.amount, total_cost));
    }
    
    let mut key_id = KEY_ID.load(deps.storage)? + 1;

    for i in 1..=quantity {
        let mut seed = combine_u64_with_addr(env.block.time.seconds(), &info.sender.clone());
        seed = hash_two_numbers(seed, i as u64);

        let new_chest = ChestKey {
            key_id : key_id.clone(),
            key_type : key_type.clone(),
            seed: seed,
        };

        user_data.chest_keys.push(new_chest);
        key_id += 1;
    }

    USERS_DATA.save(deps.storage, info.sender.clone(), &user_data)?;
    KEY_ID.save(deps.storage, &key_id)?;

    Ok(
        Response::new()
        .add_attribute("action", format!("Bought {} key", key_type))
        .add_message(CosmosMsg::Bank(BankMsg::Send {
            to_address: state.fee_collector.clone().to_string(),
            amount: coins(sent_funds.amount.clone().into(), sent_funds.denom.clone()),
        }))
    )
}

fn buy_bonus_key(deps : DepsMut, info : MessageInfo, env : Env) -> Result<Response, ContractError> {
    let state = STATE.load(deps.storage)?;
    
    let mut user_data = match USERS_DATA.may_load(deps.storage, info.sender.clone()) {
        Ok(Some(user)) => user,
        Ok(None) => return standard_error("user does not exist".to_string()),
        Err(e) => return standard_error(e.to_string())
    };

    if env.block.time.seconds() < user_data.last_bonus_key_purchase.saturating_mul(state.bonus_key_cooldown) {
        return standard_error(format!(
            "Cooldown active. wait more {} before purchasing your bonus Key with HONOR", 
            env.block.time.seconds().saturating_sub(user_data.last_bonus_key_purchase.saturating_mul(state.bonus_key_cooldown)))
        )
    }
    
    let key_id = KEY_ID.load(deps.storage)? + 1;

    user_data.chest_keys.push(ChestKey {
        key_id : key_id.clone(),
        key_type : "rare".to_string(),
        seed: combine_u64_with_addr(env.block.time.seconds(), &info.sender.clone()),
    });

    USERS_DATA.save(deps.storage, info.sender.clone(), &user_data)?;
    KEY_ID.save(deps.storage, &key_id)?;

    Ok(
        Response::new()
        .add_attribute("action", "Bought rare bonus key")
        .add_message(CosmosMsg::Wasm(WasmMsg::Execute {
            contract_addr: state.main_contract.clone(),
            msg: to_json_binary(
                &(BattlegroundExecuteMsg::UpdateUserDataRemote { 
                    user: info.sender.clone(), 
                    operations: vec![
                        Operation::DecreaseHonorBalance {
                            amount : state.bonus_key_cost.clone()
                        }
                    ] 
                })
            ).unwrap(),
            funds: vec![],
        }))
    )
}

fn claim_items(deps : DepsMut, info : MessageInfo, env : Env, items_catalog_id : Vec<u32>, token_id : String) -> Result<Response, ContractError> {

    let state = STATE.load(deps.storage)?;

    let mut user_data = match USERS_DATA.may_load(deps.storage, info.sender.clone()) {
        Ok(Some(user)) => user,
        Ok(None) => return standard_error("user does not exist".to_string()),
        Err(e) => return standard_error(e.to_string())
    };

    for item_catalog_id in items_catalog_id.iter() {
        ensure!(user_data.redeemable_items.contains(&item_catalog_id), standard_unwrapped_error(format!("Item catalog id {} does not exist", item_catalog_id)));
    }

    user_data.redeemable_items.retain(|item| !items_catalog_id.contains(&item));

    USERS_DATA.save(deps.storage, info.sender.clone(), &user_data)?;

    Ok(Response::new()
        .add_attribute("action", "claim_items")
        .add_attribute("token_id", token_id.clone())
        .add_attribute("items_count", items_catalog_id.len().to_string())
        .add_message(CosmosMsg::Wasm(WasmMsg::Execute {
            contract_addr: state.main_contract.clone(),
            msg: to_json_binary(
                &(BattlegroundExecuteMsg::UpdateUserDataRemote { 
                    user: info.sender.clone(), 
                    operations: vec![
                        Operation::CreditItems { items_metadata: items_catalog_id, token_id: token_id, user_owner: info.sender.clone(), seed: env.block.time.seconds() as u32 }
                    ] 
                })
            ).unwrap(),
            funds: vec![],
        }))
    )
}

fn deposit_token(deps : DepsMut, info : MessageInfo) -> Result<Response, ContractError> {

    let mut state = STATE.load(deps.storage)?;

    ensure!(info.sender.clone() == state.admin, standard_unwrapped_error("Only the admin can call this function".to_string()));

    for token in info.funds.iter() {

        let entry = state.bank.native_tokens
            .entry(token.denom.clone())
            .or_insert(Uint128::zero());

        *entry = entry.saturating_add(token.amount);

    }

    STATE.save(deps.storage, &state)?;

    Ok(Response::new()
        .add_attribute("action", "deposit_tokens")
    )
}

fn deposit_cw20_token(deps : DepsMut, _env : Env, info : MessageInfo, message : Cw20ReceiveMsg) -> Result<Response, ContractError> {

    let msg: TokenReceiveMsg = from_json(&message.msg)?;

    let mut state = STATE.load(deps.storage)?;

    match msg {
        TokenReceiveMsg::DepositTokenForTreasury {} => {

            ensure!(message.sender.clone() == state.admin.to_string(), standard_unwrapped_error("Only the admin can call this function".to_string()));

            let entry = state.bank.native_tokens
                .entry(info.sender.to_string().clone())
                .or_insert(Uint128::zero());

            *entry = entry.saturating_add(message.amount.clone());

            STATE.save(deps.storage, &state)?;

            Ok(Response::new()
                .add_attribute("action", "deposit_token")
                .add_attribute("token", info.sender.to_string().clone())
                .add_attribute("amount", message.amount.clone())
            )
        }
    }
}

fn withdraw_token_from_treasury(deps : DepsMut, info : MessageInfo, denom : String, amount : Uint128, is_native : bool) -> Result<Response, ContractError> {

    let mut state = STATE.load(deps.storage)?;

    ensure!(info.sender.clone() == state.admin, standard_unwrapped_error("Only the admin can call this function".to_string()));

    if is_native {
        let entry = state.bank.native_tokens
            .entry(denom.clone())
            .or_insert(Uint128::zero());

        ensure!(*entry >= amount, standard_unwrapped_error(format!("Not enough {} in the treasury", denom.clone())));

        *entry = entry.saturating_sub(amount);

        STATE.save(deps.storage, &state)?;

        Ok(Response::new()
            .add_attribute("action", "withdraw_native_token_from_treasury")
            .add_attribute("denom", denom.clone())
            .add_attribute("amount", amount.to_string())
            .add_message(CosmosMsg::Bank(BankMsg::Send {
                to_address: info.sender.to_string(),
                amount: coins(amount.into(), denom),
            })))
    } else {
        let entry = state.bank.cw20_tokens
            .entry(denom.clone())
            .or_insert(Uint128::zero());

        ensure!(*entry >= amount, standard_unwrapped_error(format!("Not enough {} in the treasury", denom.clone())));

        *entry = entry.saturating_sub(amount);

        STATE.save(deps.storage, &state)?;

        Ok(Response::new()
            .add_attribute("action", "withdraw_cw20_token_from_treasury")
            .add_attribute("denom", denom.clone())
            .add_attribute("amount", amount.to_string())
            .add_message(send_tokens(amount, info.sender.to_string(), denom)))
    }
}

fn withdraw_nft_from_treasury(deps : DepsMut, info : MessageInfo, nfts : Vec<NftKey>) -> Result<Response, ContractError> {

    let mut state = STATE.load(deps.storage)?;

    ensure!(info.sender.clone() == state.admin, standard_unwrapped_error("Only the admin can call this function".to_string()));


    let mut messages : Vec<CosmosMsg> = Vec::new();
    for nft in nfts {
        messages.push(send_nft(nft.collection.clone(), nft.token_id.clone(), info.sender.clone().to_string()));
        state.bank.nfts.retain(|x| x.collection != nft.collection || x.token_id != nft.token_id);
    }

    STATE.save(deps.storage, &state)?;

    Ok(Response::new().add_messages(messages))
}