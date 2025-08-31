use cosmwasm_std::{Addr, Deps, StdError, StdResult};

use crate::{datatypes::{InuHuntGame, NftKey, RewardOdds, TokenData}, msg::{QueryStateResponse, QueryUserDataResponse, RewardConfig}, state::{CHEST_REWARDS, TOKENS_DATA, TOKENS_GAME, USERS_DATA}};

pub(crate) fn get_user_data(deps : Deps, address : Addr) -> StdResult<QueryUserDataResponse> {
    let user_data = match USERS_DATA.may_load(deps.storage, address) {
        Ok(Some(data)) => data,
        Ok(None) => return Err(StdError::not_found("User data not found")),
        Err(e) => return Err(StdError::generic_err(format!("Error loading user data: {}", e))),
    };

    let locked_tokens = user_data.locked_tokens.iter().map(|(collection, tokens_id)| {
        tokens_id.iter().map(|id| NftKey {
            collection: collection.clone(),
            token_id: id.clone(),
        }).collect::<Vec<NftKey>>()
    }).flat_map(|x| x).collect::<Vec<NftKey>>();

    Ok(QueryUserDataResponse {
        locked_tokens : locked_tokens,
        redeemable_items : user_data.redeemable_items,
        chest_keys : user_data.chest_keys,
        redeemable_chests : user_data.redeemable_chests,
        active_hunts : user_data.active_hunts
    })
}

pub(crate) fn get_state(deps : Deps) -> StdResult<QueryStateResponse> {
    let state = crate::state::STATE.load(deps.storage)?;
    Ok(QueryStateResponse {
        accepted_collections : state.accepted_collections,
        local_chain_prefix : state.local_chain_prefix,
        min_lockout_time : state.min_lockout_time,
        min_action_cooldown_time : state.min_action_cooldown_time,
        inu_hunt_config : state.inu_hunt_config,
        bank : state.bank,
        key_costs : state.key_costs,
    })
}

pub(crate) fn get_inu_hunt_game(deps : Deps, game_id : u64) -> StdResult<InuHuntGame> {
    let games = TOKENS_GAME
        .prefix(game_id)
        .range(deps.storage, None, None, cosmwasm_std::Order::Ascending)
        .map(|item| item.map(|(_, game)| game))
        .next().unwrap();

    match games {
        Ok(game) => Ok(game),
        Err(_) => Err(StdError::not_found("InuHuntGame not found for the given game_id")),
    }
}

pub(crate) fn get_rewards(deps : Deps, chest_type : String) -> StdResult<Vec<RewardConfig>> {
    let rewards = CHEST_REWARDS.may_load(deps.storage, chest_type.clone())?;
    match rewards {
        Some(rewards) => Ok(
            rewards.iter().map(|x| x.to_config(chest_type.clone())).collect::<Vec<RewardConfig>>()
        ),
        None => Err(StdError::not_found("Rewards not found for the given chest type")),
    }
}

pub(crate) fn get_tokens_data(deps : Deps, tokens : Vec<NftKey>) -> StdResult<Vec<TokenData>> {
    let mut token_data_list = Vec::new();
    
    for token in tokens {
        let data = TOKENS_DATA.may_load(deps.storage, (token.collection.clone(), token.token_id.clone()))?;
        match data {
            Some(data) => token_data_list.push(data),
            None => return Err(StdError::not_found("TokenData not found for the given NftKey")),
        }
    }
    
    Ok(token_data_list)
}