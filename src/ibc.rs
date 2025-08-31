#[cfg(not(feature = "library"))]
use cosmwasm_std::{ensure, Ibc3ChannelOpenResponse, IbcBasicResponse, IbcChannelCloseMsg, IbcChannelConnectMsg, IbcChannelOpenMsg, IbcChannelOpenResponse, IbcOrder, IbcPacketAckMsg, IbcPacketReceiveMsg, IbcPacketTimeoutMsg, IbcReceiveResponse, StdError};
use cosmwasm_std::{entry_point, from_json, to_json_binary, Addr, Binary, CosmosMsg, DepsMut, Env, StdResult, WasmMsg};

use crate::contract::{lock_nft, unlock_nft};
use crate::datatypes::{AckMessage, IbcPacketOutgoing, PacketType, State};
use crate::helpers::{convert_bech32_address, get_channel_key, standard_unwrapped_error};
use crate::msg::BattlegroundExecuteMsg;
use crate::state::STATE;
use crate::{datatypes::ChannelInfo, state::{CHANNELS}};

const IBC_APP_VERSION: &str = "gamefi-satellite-protocol-v1";

#[cfg_attr(not(feature = "library"), entry_point)]
pub fn ibc_channel_open(
    deps: DepsMut,
    env: Env,
    msg: IbcChannelOpenMsg
) -> StdResult<IbcChannelOpenResponse> {
    let channel = msg.channel();
    let channel_key = get_channel_key(channel.clone());

    ensure!(CHANNELS.load(deps.storage, channel_key.clone()).is_ok_and(|x| !x.finalized), StdError::generic_err("channel already exists"));
 
    if msg.channel().order != IbcOrder::Unordered {
        return Err(StdError::generic_err("only un-ordered channels are supported"));
    }
 
    if let Some(counter_version) = msg.counterparty_version() {
        if counter_version != IBC_APP_VERSION {
            return Err(StdError::generic_err(format!(
                "Counterparty version must be `{IBC_APP_VERSION}`"
            )));
        }
    }

    CHANNELS.save(deps.storage, channel_key, &ChannelInfo {
        channel_id: channel.endpoint.channel_id.clone(),
        finalized: false,
        opened_at : env.block.time.seconds()
    })?;
 
    Ok(Some(Ibc3ChannelOpenResponse {
        version: IBC_APP_VERSION.to_string(),
    }))
}
 
#[cfg_attr(not(feature = "library"), entry_point)]
pub fn ibc_channel_connect(
    deps: DepsMut,
    _env: Env,
    msg: IbcChannelConnectMsg,
) -> StdResult<IbcBasicResponse> {

    let channel_key = get_channel_key(msg.channel().clone());

    let mut channel_info = match CHANNELS.load(deps.storage, channel_key.clone()) {
        Ok(channel) => channel,
        Err(err) => return Err(standard_unwrapped_error(format!("Error : {}", err.to_string())))
    };

    ensure!(!channel_info.finalized, StdError::generic_err("channel already finalized"));

    // at this point, we are finished setting up the channel and can mark it as finalized
    channel_info.finalized = true;

    CHANNELS.save(deps.storage, channel_key, &channel_info)?;
 
    Ok(IbcBasicResponse::new().add_attribute("channel_initialization", "done"))
}
 
#[cfg_attr(not(feature = "library"), entry_point)]
pub fn ibc_channel_close(
    deps: DepsMut,
    _env: Env,
    msg: IbcChannelCloseMsg,
) -> StdResult<IbcBasicResponse> {
    let channel_key = get_channel_key(msg.channel().clone());
    CHANNELS.remove(deps.storage, channel_key);
    Ok(IbcBasicResponse::new())
}

//MAIN IBC LOGIC HERE

#[cfg_attr(not(feature = "library"), entry_point)]
pub fn ibc_packet_receive(
    mut deps: DepsMut,
    env: Env,
    msg: IbcPacketReceiveMsg,
) -> StdResult<IbcReceiveResponse> {

    let state : State = STATE.load(deps.storage)?;
    let decoded_msg : IbcPacketOutgoing = from_json(msg.packet.data)?;
    let ack : Binary;

    match decoded_msg.packet_type {
        PacketType::LockRequest { user, token_id, collection, native_address } => {
            
            //Parse originaal address to local address, if the local chain is INJ, the message must include the local address
            let local_address = match convert_bech32_address(user.to_string(), state.local_chain_prefix.clone()) {
                Ok(addr) => addr,
                Err(_) => {
                    let address = match native_address {
                        Some(addr) if addr.starts_with(&state.local_chain_prefix) => addr,
                        _ => {
                            let err_msg = "equivalent INJ address is required.".to_string();
                            let ack = to_json_binary(&AckMessage::Error { error: err_msg })?;
                            return Ok(
                                IbcReceiveResponse::new(ack)
                                    .add_attribute("from", decoded_msg.chain_prefix.clone())
                            );
                        }
                    };
                    address
                }
            };

            match lock_nft(&mut deps, env, local_address.clone(), token_id.clone(), collection.clone()) {
                Ok(result) => {
                    if !result {
                        ack = to_json_binary(&AckMessage::Error { error: "Error while locking remote NFT".to_string() })?;
                    } else {
                        ack = to_json_binary(&AckMessage::Success {})?;
                    }
                },
                Err(err) => {
                    ack = to_json_binary(&AckMessage::Error { error: format!("Error : {}", err.to_string()) })?;
                }
            };

            Ok(
                IbcReceiveResponse::new(ack)
                .add_attribute("from", decoded_msg.chain_prefix.clone())
                .add_attribute("ibc_packet_type", "lock_request")
                .add_attribute("from_address", user.to_string().clone())
                .add_attribute("local_address", local_address.clone())
                .add_attribute("token_key", format!("{};{}", collection.clone(), token_id.clone()))
                .add_message(CosmosMsg::Wasm(WasmMsg::Execute {
                    contract_addr: state.main_contract.clone(),
                    msg: to_json_binary(
                        &(BattlegroundExecuteMsg::UpdateUserDataRemote {
                                user : Addr::unchecked(local_address.clone()),
                                operations : Vec::new()
                        })
                    ).unwrap(),
                    funds: vec![],
                }))
            )
        },
        PacketType::UnlockRequest { user, token_id, collection , native_address} => {

            let local_address = match convert_bech32_address(user.to_string(), state.local_chain_prefix.clone()) {
                Ok(addr) => addr,
                Err(_) => {
                    if let Some(address) = native_address {
                        //If the address is provided, we can use it
                        address.to_string()
                    } else {
                        //If the address is not provided, we cannot proceed
                        let ack = to_json_binary(&AckMessage::Error { error: "equivalent INJ address is required.".to_string() })?;
                        return Ok(
                            IbcReceiveResponse::new(ack)
                            .add_attribute("from", decoded_msg.chain_prefix.clone())
                        )
                    }
                }
            };

            match unlock_nft(deps, env, local_address.clone(), token_id.clone(), collection.clone()) {
                Ok(result) => {
                    if !result {
                        ack = to_json_binary(&AckMessage::Error { error: "Error while unlocking NFT".to_string() })?;
                    } else {
                        ack = to_json_binary(&AckMessage::Success {})?;
                    }
                },
                Err(err) => {
                    ack = to_json_binary(&AckMessage::Error { error: format!("Error : {}", err.to_string()) })?;
                }
            };

            Ok(
                IbcReceiveResponse::new(ack)
                .add_attribute("from", decoded_msg.chain_prefix.clone())
                .add_attribute("ibc_packet_type", "unlock_request")
                .add_attribute("from_address", user.to_string().clone())
                .add_attribute("local_address", local_address)
                .add_attribute("token_key", format!("{};{}", collection.clone(), token_id.clone()))
                .add_attribute("token_key", format!("{};{}", collection.clone(), token_id.clone()))
            )
        }
    }
}

//CURRENTLY COMMUNICATION IS ONE-WAY

#[cfg_attr(not(feature = "library"), entry_point)]
pub fn ibc_packet_ack(
    _deps: DepsMut,
    _env: Env,
    _msg: IbcPacketAckMsg,
) -> StdResult<IbcBasicResponse> {
    Ok(IbcBasicResponse::new())
}
 
#[cfg_attr(not(feature = "library"), entry_point)]
pub fn ibc_packet_timeout(
    _deps: DepsMut,
    _env: Env,
    _msg: IbcPacketTimeoutMsg,
) -> StdResult<IbcBasicResponse> {
    Ok(IbcBasicResponse::new())
}