WITH new_group AS (
    INSERT INTO groups (name, owner)
    VALUES ($1, $2)
    RETURNING id
)
INSERT INTO group_members (group_id, user_id, role)
SELECT id, $2, 'admin'
FROM new_group
RETURNING group_id
