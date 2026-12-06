SELECT EXISTS (
    SELECT 1
    FROM group_members
    WHERE group_id = $1
        AND user_id = $2
) AS "is_member!"
