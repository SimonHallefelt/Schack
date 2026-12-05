# data.txt will contain, for every position of every match in raw_data.txt:
#   <score> <side_to_move> <12 bitboards>
# score:         game result from white's view (1.0 white won, 0.5 draw, 0.0 black won)
# side_to_move:  1 if white is to move, 0 if black is to move
# bitboards:     wP wN wB wR wQ wK bP bN bB bR bQ bK (square index = col + 8 * row)
#
# Run from the repository root:  python src/AI/make_data.py

import os

HERE = os.path.dirname(os.path.abspath(__file__))
RAW_DATA = os.path.join(HERE, "data", "raw_data.txt")
DATA = os.path.join(HERE, "data", "data.txt")

# order of the bitboards in data.txt, must match PIECE_ORDER in train_model.ipynb and bit_bot_AI.rs
PIECE_ORDER = [1, 2, 3, 4, 5, 6, -1, -2, -3, -4, -5, -6]

pieces_lookup = {'K': 6, 'Q': 5, 'R': 4, 'B': 3, 'N': 2, 'P': 1}
columns_lookup = {'a': 0, 'b': 1, 'c': 2, 'd': 3, 'e': 4, 'f': 5, 'g': 6, 'h': 7}


def sq(col, row):
    return 1 << (col + 8 * row)


def get_new_board():
    board = {p: 0 for p in PIECE_ORDER}
    board[6] = sq(4, 0)
    board[5] = sq(3, 0)
    board[4] = sq(0, 0) | sq(7, 0)
    board[3] = sq(2, 0) | sq(5, 0)
    board[2] = sq(1, 0) | sq(6, 0)
    board[1] = 0xFF << 8
    board[-6] = sq(4, 7)
    board[-5] = sq(3, 7)
    board[-4] = sq(0, 7) | sq(7, 7)
    board[-3] = sq(2, 7) | sq(5, 7)
    board[-2] = sq(1, 7) | sq(6, 7)
    board[-1] = 0xFF << 48
    return board


def piece_at(board, bit):
    for p in PIECE_ORDER:
        if board[p] & bit:
            return p
    return 0


def print_board(board):
    symbols = {1: 'P', 2: 'N', 3: 'B', 4: 'R', 5: 'Q', 6: 'K'}
    for row in range(7, -1, -1):
        line = []
        for col in range(8):
            p = piece_at(board, sq(col, row))
            if p == 0:
                line.append('.')
            elif p > 0:
                line.append(symbols[p])
            else:
                line.append(symbols[-p].lower())
        print(' '.join(line))
    print()


def make_move(board, piece, start, end, promotion):
    """piece is signed (positive = white). start/end are [col, row]."""
    from_bit = sq(*start)
    to_bit = sq(*end)
    sign = 1 if piece > 0 else -1

    # normal capture: remove whatever opponent piece stands on the target square
    captured = piece_at(board, to_bit)
    if captured != 0:
        board[captured] &= ~to_bit
    # en passant: pawn moves diagonally onto an empty square
    elif abs(piece) == 1 and start[0] != end[0]:
        board[-sign] &= ~sq(end[0], start[1])

    # castling: also move the rook
    if abs(piece) == 6 and abs(start[0] - end[0]) == 2:
        row = start[1]
        if end[0] < start[0]:
            board[4 * sign] = (board[4 * sign] & ~sq(0, row)) | sq(3, row)
        else:
            board[4 * sign] = (board[4 * sign] & ~sq(7, row)) | sq(5, row)

    board[piece] &= ~from_bit
    if promotion:
        board[promotion * sign] |= to_bit
    else:
        board[piece] |= to_bit


def parse_move(move, turn):
    """returns (piece, start, end, promotion); turn is 1 for white, -1 for black"""
    if move[0] == 'O':
        r = 0 if turn == 1 else 7
        end_col = 6 if move == 'O-O' else 2
        return 6, [4, r], [end_col, r], 0
    piece = pieces_lookup[move[0]]
    start = [columns_lookup[move[1]], int(move[2])]
    end = [columns_lookup[move[4]], int(move[5])]
    promotion = pieces_lookup[move[7]] if len(move) > 7 else 0
    return piece, start, end, promotion


def main():
    with open(RAW_DATA, "r") as f:
        matches = [line.split() for line in f if line.strip()]

    rows = []
    for match in matches:
        result = match[0]
        moves = match[3:]
        if result == '1':
            score = 1.0
        elif result == '-1':
            score = 0.0
        else:  # '3' = draw
            score = 0.5

        board = get_new_board()
        turn = 1
        for move in moves:
            piece, start, end, promotion = parse_move(move, turn)
            make_move(board, piece * turn, start, end, promotion)
            turn *= -1
            side_to_move = 1 if turn == 1 else 0
            # write the values now: the board dict is changed again by the next move
            rows.append(f"{score} {side_to_move} " + " ".join(str(board[p]) for p in PIECE_ORDER))

    with open(DATA, "w") as f:
        f.write("\n".join(rows) + "\n")

    print(f"Done! {len(matches)} matches, {len(rows)} positions written to {DATA}")


if __name__ == "__main__":
    main()
