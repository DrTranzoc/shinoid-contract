# Satellite NFT contract v.0.1

This is a template to build NFT satellite smart contracts, that handles the atomic LOCKING and UNLOCKING of NFTs.
It's made to ensure that you can virtually transfer one NFT 

## Features

- Lock/Unlock NFTs (IBC) : Automatically handles STATE restoration upon timeout or controlled failures on ACKs
- Queries to get user datas and pending packets


pub(crate) fn convert_bech32_address(addr : String, prefix : String) -> StdResult<String> {

    if prefix == "inj" {
        return Err(ensure_error("INJ address are not bech32".to_string()))
    }

    return match any_addr_to_prefix_addr(addr, &prefix) {
        Ok(address) => Ok(address),
        Err(_) => Err(ensure_error(format!("Error while converting addresses from to new prefix {}", prefix)))
    }
}