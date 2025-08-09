#[cfg(test)]
mod tests {
    use crate::helpers::generate_initial_grid;

    #[test]
    fn create_board() {
        let (board, starting_position) = generate_initial_grid(84938, 2);
        println!("board : {:?}", board);
        println!("starting position {:#?}", starting_position)
    }

}