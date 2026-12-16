WITH updated AS (
    UPDATE groups
    SET image = $2,
        image_ext = $3
    WHERE id = $1
    RETURNING 1
)
INSERT INTO group_updates (group_id, changed_by, image_changed)
SELECT $1, $4, TRUE
FROM updated
