export type UserInfo = {
    username: string;
    pfp: string;
};

export type GroupInfo = {
    id: string;
    name: string;
    image: string;
};

export type TaskInfo = {
    id: string;
    name: string;
    color: string;
    emoji: string;
    group_id: string;
};
export type ActivityInfo = {
    user_id: string,
    task: TaskInfo,
    start: number,
    end: number|null
}
export type TimelineActivityInfo = {
    task: TaskInfo;
    start: number;
    end: number | undefined | null;
};

export type TimelineInfo = {
    [key: string]: Array<TimelineActivityInfo>;
};
