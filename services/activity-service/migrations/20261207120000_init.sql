CREATE TABLE tasks (
    id UUID PRIMARY KEY DEFAULT uuidv7(),
    group_id UUID NOT NULL,
    name TEXT NOT NULL,
    color VARCHAR(6) NOT NULL,
    emoji TEXT NOT NULL CHECK (char_length(emoji) = 1)
);

CREATE INDEX tasks_by_group_id ON tasks(group_id);

CREATE TABLE activities (
    id UUID PRIMARY KEY DEFAULT uuidv7(),
    user_id UUID NOT NULL,
    task_id UUID NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    start_time BIGINT NOT NULL,
    end_time BIGINT CHECK (end_time IS NULL OR end_time >= start_time)
);

CREATE INDEX activities_by_user_start ON activities(user_id, start_time DESC);

CREATE INDEX activities_by_task_id ON activities(task_id);

CREATE UNIQUE INDEX activities_one_active_per_user ON activities(user_id)
WHERE end_time IS NULL;
