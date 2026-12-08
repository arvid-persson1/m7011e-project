INSERT INTO tasks (group_id, name, color, emoji)
VALUES ($1, $2, $3, $4)
RETURNING id
