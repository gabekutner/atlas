function getFailure(response: Response): Promise<never> {
    return response
        .json()
        .then((failure) => Promise.reject(new Error(failure.message)), () => Promise.reject(new Error("Something went wrong.")));
}

function request<Body = undefined>(method: string, path: string, body?: object): Promise<Body> {
    return fetch(path, {method, headers: {"Content-Type": "application/json"}, body: body && JSON.stringify(body)})
        .catch(() => Promise.reject(new Error("Something went wrong.")))
        .then((response) => (response.ok ? response.text() : getFailure(response)))
        .then((text) => (text ? JSON.parse(text) : undefined));
}

export default request;
