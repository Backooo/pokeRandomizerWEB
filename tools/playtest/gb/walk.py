"""Gen 1 walking by coordinates (wYCoord/wXCoord), one tile at a time."""
Y, X, MAP = 0xD361, 0xD362, 0xD35E
HOLD = 10


def pos(g):
    return g.m(MAP), g.m(X), g.m(Y)


def step(g, direction):
    before = pos(g)
    for _ in range(6):
        g.pb.button(direction, HOLD)
        g.wait(18)
        if pos(g) != before:
            g.wait(4)
            return True
    return False


def walk(g, path):
    """path: a string like 'RRRRUUUUU'; stops and reports when blocked."""
    names = {"U": "up", "D": "down", "L": "left", "R": "right"}
    for i, d in enumerate(path):
        if not step(g, names[d]):
            raise RuntimeError(f"blocked at step {i} ({d}) at {pos(g)}")
    g.wait(30)
    return pos(g)


def free_blocks(g):
    """9 x 10 grid of the visible 16-px blocks, True where the player can stand; player at (4, 4)."""
    c = g.pb.game_area_collision()
    return [[bool(c[2 * r + 1, 2 * k]) for k in range(10)] for r in range(9)]


def bfs(free, goals):
    from collections import deque
    start = (4, 4)
    prev = {start: None}
    queue = deque([start])
    moves = {"U": (-1, 0), "D": (1, 0), "L": (0, -1), "R": (0, 1)}
    while queue:
        cell = queue.popleft()
        if cell in goals:
            path = ""
            while prev[cell]:
                cell, d = prev[cell]
                path = d + path
            return path
        for d, (dr, dk) in moves.items():
            n = (cell[0] + dr, cell[1] + dk)
            if 0 <= n[0] < 9 and 0 <= n[1] < 10 and n not in prev and free[n[0]][n[1]]:
                prev[n] = (cell, d)
                queue.append(n)
    return None


def head(g, direction, target_x=None, until=None, steps=200):
    """Walks toward the screen edge in `direction` ('U' or 'D'), nearest to map column target_x."""
    names = {"U": "up", "D": "down", "L": "left", "R": "right"}
    for _ in range(steps):
        if until and until():
            return True
        free = free_blocks(g)
        _, x, y = pos(g)
        row = 0 if direction == "U" else 8
        goals = [(row, k) for k in range(10) if free[row][k]]
        if target_x is not None:
            goals.sort(key=lambda cell: abs(x + cell[1] - 4 - target_x))
        path = None
        for goal in goals:
            path = bfs(free, {goal})
            if path:
                break
        if not path:
            path = direction
        for d in path[:3]:
            if not step(g, names[d]):
                break
    return until() if until else False
