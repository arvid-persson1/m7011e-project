INSERT INTO invites (group_id, created_by)
VALUES ($1, $2)
RETURNING id
