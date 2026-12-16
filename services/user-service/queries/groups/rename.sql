WITH updated AS (
    UPDATE groups
    SET name = $2
    WHERE id = $1
        AND name IS DISTINCT FROM $2
    RETURNING OLD.name
)
INSERT INTO group_updates (group_id, changed_by, old_name_if_changed)
SELECT $1, $3, name
FROM updated
