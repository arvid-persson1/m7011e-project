import type { Activity } from "./components/activity.svelte";
import { apiFetch, apiPost } from "./api";

// Class acts as a layer between method calls and api requests
// Used to implement dummy values in order to test without api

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
    return apiFetch<{name: string,image: string}>("/group/"+uuid);
}

export async function getGroups(): Promise<Array<GroupInfo>> {
    return apiFetch("/groups");
}

export async function getLatestActivities(): Promise<Array<Activity>> {
    return [
        {user: "f105", task_group: "2163", task_name: "League", task_color: "dd88ff", task_emojie: "🕹️", start: Math.floor(Date.now()/100000)*100-2000, end: null},
        {user: "f105", task_group: "91a2", task_name: "Gaming", task_color: "88ddff", task_emojie: "🕹️", start: 1796193600, end: 1796213600},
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
    const newId = await apiPost("/group/", name)
    return newId;
}

export async function getGroupTimeline(group:string) {
    let dayStamp = new Date();
    dayStamp.setMinutes(0);
    dayStamp.setSeconds(0);
    dayStamp.setMilliseconds(0);
    let baseTime = dayStamp.getTime()/1000; // Used to make the dummy data always be based around current hour
    return {
        "ea65": [
            {task_name: "Study", task_color: "ffdd11",task_emojie: "📖", start: baseTime-15.3*3600, end: baseTime-13*3600},
            {task_name: "Gaming", task_color: "88ddff",task_emojie: "🕹️", start: baseTime-21.7*3600, end: baseTime-20*3600},
        ],
        "f105":[
            {task_name: "Gaming", task_color: "88ddff",task_emojie: "🕹️", start: baseTime-5.3*3600, end: baseTime-2*3600},
            {task_name: "Gaming", task_color: "88ddff",task_emojie: "🕹️", start: baseTime-1*3600, end: null},
        ],
        "53ba": [
            {task_name: "Baking", task_color: "aaeebb",task_emojie: "🍪", start:  baseTime-1.3*3600, end:  baseTime-0.3*3600},
            {task_name: "Baking", task_color: "aaeebb",task_emojie: "🍪", start: baseTime-11.3*3600, end: baseTime-8.1*3600},
        ]
    }
}