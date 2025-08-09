use bech32_addr_converter::converter::any_addr_to_prefix_addr;
use cosmwasm_std::{to_json_binary, Addr, CosmosMsg, IbcChannel, Response, StdError, StdResult, Uint128, WasmMsg};
use cw20::Cw20ExecuteMsg;
use cw721::Cw721ExecuteMsg;
use sha2::{Digest, Sha256};
use crate::ContractError;

pub(crate) fn standard_error(message : String) -> Result<Response, ContractError> {
    return Err(ContractError::Std(StdError::generic_err(format!("error : ||{}||", message.clone()))));
}

pub(crate) fn standard_unwrapped_error(message : String) -> StdError {
    return StdError::generic_err(format!("error : ||{}||", message.clone()));
}

pub(crate) fn send_nft(collection : String, token_id : String, recipient : String) -> CosmosMsg {
    return CosmosMsg::Wasm(WasmMsg::Execute {
        contract_addr: collection.clone(),
        msg: to_json_binary(
            &(Cw721ExecuteMsg::TransferNft {
                token_id,
                recipient,
            }),
        ).unwrap(),
        funds: vec![],
    });
}

pub(crate) fn send_tokens(amount : Uint128, recipient : String, cw20_contract : String) -> CosmosMsg {
    let msg = CosmosMsg::Wasm(WasmMsg::Execute {
        contract_addr: cw20_contract,
        msg: to_json_binary(
            &(Cw20ExecuteMsg::Transfer { 
                recipient, 
                amount
            })
        ).unwrap(),
        funds: vec![],
    });
    return msg;
}

pub(crate) fn get_channel_key(channel : IbcChannel) -> (String, String) {
    return (channel.endpoint.port_id, channel.endpoint.channel_id);
}

pub(crate) fn get_advanced_token_key(collection : String, token_id : String) -> String {
    return format!("{}+{}", collection, token_id);
}

pub(crate) fn generate_initial_grid(seed: u32, bonus_checkpoints: u8) -> ([[u8; 8]; 8], (u8,u8)) {
    let mut rng_seed = seed;
    let mut board = [[0u8; 8]; 8];

    fn rand_u8(seed: &mut u32) -> u8 {
        *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        ((*seed >> 16) & 0x7) as u8
    }

    fn manhattan(p1: (u8, u8), p2: (u8, u8)) -> u8 {
        (p1.0 as i8 - p2.0 as i8).abs() as u8 + (p1.1 as i8 - p2.1 as i8).abs() as u8
    }

    fn bfs(grid: &[[u8; 8]; 8], start: (u8, u8), target: (u8, u8)) -> Option<u8> {
        use std::collections::VecDeque;
        let mut visited = [[false; 8]; 8];
        let mut queue = VecDeque::new();
        queue.push_back((start, 0));
        visited[start.0 as usize][start.1 as usize] = true;

        while let Some(((x, y), dist)) = queue.pop_front() {
            if (x, y) == target {
                return Some(dist);
            }
            for (nx, ny) in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
                if nx < 8 && ny < 8 && !visited[nx as usize][ny as usize] && grid[nx as usize][ny as usize] != 1 {
                    visited[nx as usize][ny as usize] = true;
                    queue.push_back(((nx, ny), dist + 1));
                }
            }
        }
        None
    }

    // Place player
    let start_x = rand_u8(&mut rng_seed);
    let start_y = rand_u8(&mut rng_seed);
    let start = (start_x, start_y);
    board[start_x as usize][start_y as usize] = 4;

    // Place goal
    let goal = loop {
        let gx = rand_u8(&mut rng_seed);
        let gy = rand_u8(&mut rng_seed);
        let goal_pos = (gx, gy);
        if goal_pos != start && manhattan(goal_pos, start) >= 8 {
            board[gx as usize][gy as usize] = 1;
            break goal_pos;
        }
    };

    let direct_path = bfs(&board, start, goal).unwrap_or(20);

    let max_attempts_per_checkpoint = 50;
    let mut placed = 0;

    while placed < bonus_checkpoints {
        let mut checkpoint_placed = false;

        for _ in 0..max_attempts_per_checkpoint {
            let cx = rand_u8(&mut rng_seed);
            let cy = rand_u8(&mut rng_seed);
            let cp = (cx, cy);

            if cp == start || cp == goal || board[cx as usize][cy as usize] != 0 {
                continue;
            }

            board[cx as usize][cy as usize] = 2;

            if let Some(to_cp) = bfs(&board, start, cp) {
                if let Some(cp_to_goal) = bfs(&board, cp, goal) {
                    let max_allowed_steps = (direct_path * 3 + 1) / 2;
                    if to_cp + cp_to_goal <= max_allowed_steps {
                        checkpoint_placed = true;
                        placed += 1;
                        break;
                    }
                }
            }

            board[cx as usize][cy as usize] = 0; // Revert if not valid
        }

        // Fallback: force placement if we failed max attempts
        if !checkpoint_placed {
            // Try random free cells until one is found
            loop {
                let cx = rand_u8(&mut rng_seed);
                let cy = rand_u8(&mut rng_seed);
                if board[cx as usize][cy as usize] == 0 {
                    board[cx as usize][cy as usize] = 2;
                    placed += 1;
                    break;
                }
            }
        }
    }

    (board, start)
}

pub(crate) fn get_cell_value(grid : [[u8; 8]; 8], cell_x : u8, cell_y : u8) -> Option<u8> {
    if cell_x > 7 || cell_y > 7 {
        return None
    }
    return Some(grid[cell_x as usize][cell_y as usize]);
}

pub(crate) fn change_cell_value(mut grid : [[u8; 8]; 8], cell_x : u8, cell_y : u8, new_value : u8) -> Option<[[u8; 8]; 8]> {
    if cell_x > 7 || cell_y > 7 {
        return None
    }
    grid[cell_x as usize][cell_y as usize] = new_value;
    return Some(grid);
}

/**
 * Convert any incoming native cosmos address to any other cosmos address
 */
pub(crate) fn convert_bech32_address(addr : String, prefix : String) -> StdResult<String> {

    if prefix == "inj" {
        return Err(standard_unwrapped_error("INJ address are not bech32".to_string()))
    }

    return match any_addr_to_prefix_addr(addr, &prefix) {
        Ok(address) => Ok(address),
        Err(_) => Err(standard_unwrapped_error(format!("Error while converting addresses from to new prefix {}", prefix)))
    }
}

pub fn combine_u64_with_addr(id: u64, addr: &Addr) -> u64 {
    let mut hasher = Sha256::new();
    hasher.update(&id.to_be_bytes());
    hasher.update(addr.as_str().as_bytes());

    let hash = hasher.finalize();

    // Take first 8 bytes of the SHA-256 hash and convert to u64
    u64::from_be_bytes([
        hash[0], hash[1], hash[2], hash[3],
        hash[4], hash[5], hash[6], hash[7],
    ])
}

pub fn hash_two_numbers(a: u64, b: u64) -> u64 {
    let regenerated_a = xorshift32(&mut (a as u32));
    let regenerated_b = xorshift32(&mut (b as u32));

    let mut hasher = Sha256::new();
    hasher.update(&regenerated_a.to_be_bytes());
    hasher.update(&regenerated_b.to_be_bytes());
    let result = hasher.finalize();
    // Truncate to 32 bits
    u64::from_be_bytes([result[0], result[1], result[2], result[3], result[4], result[5], result[6], result[7]])
}

fn xorshift32(seed: &mut u32) -> u32 {
    let mut x = *seed;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *seed = x;
    x
}

// Generate a random u32 in the range [0, max)
fn random_u32(seed: &mut u32, max: u32) -> u32 {
    xorshift32(seed) % max
}

// Simple roll_number function
pub(crate) fn roll_number(seed: &mut u32 , max : u32) -> u32 {
    return random_u32(seed, max);
}