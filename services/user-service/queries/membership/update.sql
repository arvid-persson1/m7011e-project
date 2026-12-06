UPDATE group_members
SET role = COALESCE($3, role)
WHERE group_id = $1
    AND user_Id = $2
