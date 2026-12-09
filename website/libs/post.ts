import request from "./request";

function post<Body = undefined>(path: string, body?: object): Promise<Body> {
    return request<Body>("POST", path, body);
}

export default post;
