SELECT role AS "role: Role"
FROM group_members
WHERE group_id = $1
    AND user_id = $2
