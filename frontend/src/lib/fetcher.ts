import type { Activity } from "./components/activity.svelte";

export type UserInfo = {
    username: string,
    pfp: string,
}

export type GroupInfo = {
    id: string,
    name: string,
    image: string
}

export type TaskInfo = {
    id: string,
    name: string,
    color: string,
    emojie: string,
    group: string
}


const testUserData:{[key: string]: UserInfo} = {
    "ea65": {username: "James", pfp: "/testpfp/person.png"},
    "f105": {username: "Miranda", pfp: "/testpfp/person2.png"},
    "53ba": {username: "Leif", pfp: "/testpfp/person3.png"},
}

const testGroupData:{[key: string]: GroupInfo} = {
    "91a2": {name: "Friends", image: "", id: "91a2"},
    "2163": {name: "LoL Fans", image: "", id: "2163"},
}

const testTaskData:{[key: string]: TaskInfo} = {
    "a412": {id: "a412", name:"Gaming", color:"88ddff", emojie:"🕹️", group:"91a2"},
    "e17b": {id: "e17b", name:"Baking", color:"aaeebb", emojie:"🍪", group:"91a2"},
    "fa42": {id: "fa42", name:"League", color:"dd88ff", emojie:"🕹️", group:"2163"},
}

export async function getUserInfo(uuid:string) {
    return testUserData[uuid];
}

export async function getGroupInfo(uuid:string) {
    return testGroupData[uuid];
}

export async function getGroups(): Promise<Array<GroupInfo>> {
    return Object.values(testGroupData);
}

export async function getLatestActivities(): Promise<Array<Activity>> {
    return [
        {user: "f105", task_group: "91a2", task_name: "Gaming", task_color: "88ddff", task_emojie: "🕹️", start: 1796193600, end: 1796213600},
        {user: "f105", task_group: "2163", task_name: "League", task_color: "dd88ff", task_emojie: "🕹️", start: 1796284000, end: null},
        {user: "53ba", task_group: "91a2", task_name: "Baking", task_color: "aaeebb", task_emojie: "🍪", start: 1796279000, end: 1796285000},
    ]
}

export async function getTasks(): Promise<Array<TaskInfo>> {
    return Object.values(testTaskData);
}

export async function getTaskInfo(uuid:string) {
    return testTaskData[uuid];
}

export async function createGroup(name:string) {
    let newId = (Math.floor(Math.random()*899+100)).toString();
    return newId;
}

export async function getGroupTimeline(group:string) {
    return {
"ea65": [
    {task_name: "Study", task_color: "ffdd11",task_emojie: "📖", start: 1796607000, end: 1796620000},
    {task_name: "Gaming", task_color: "88ddff",task_emojie: "🕹️", start: 1796623600, end: 1796638600},
],
"f105":[
    {task_name: "Gaming", task_color: "88ddff",task_emojie: "🕹️", start: 1796593600, end: 1796613600},
    {task_name: "Gaming", task_color: "88ddff",task_emojie: "🕹️", start: 1796634000, end: null},
],
"53ba": [
    {task_name: "Baking", task_color: "aaeebb",task_emojie: "🍪", start: 1796625000, end: 1796630000},
    {task_name: "Baking", task_color: "aaeebb",task_emojie: "🍪", start: 1796679000, end: 1796685000},
]
}
}