import Head from "next/head";
import {useRouter} from "next/router";
import {useEffect, useState} from "react";
import CONST from "@website/CONST";
import Button from "@components/Button";

function Dashboard() {
    const router = useRouter();
    const [email, setEmail] = useState("");

    const setSignedOut = () => {
        fetch("/api/sessions", {method: "DELETE"})
            .then(() => router.push(CONST.ROUTES.HOME));
    };

    useEffect(() => {
        fetch("/api/account")
            .then((response) => (response.ok ? response.json() : Promise.reject()))
            .then((account) => setEmail(account.email))
            .catch(() => router.replace(CONST.ROUTES.SIGN_IN));
    }, [router]);

    return (
        <>
            <Head>
                <title>Dashboard</title>
            </Head>
            {!!email && (
                <main className="px-5 py-11 lg:px-12">
                    <h1 className="text-[28px] font-semibold tracking-tight text-ink">Dashboard</h1>
                    <p className="mt-2 mb-6 text-[15px]">Signed in as {email}.</p>
                    <Button onPress={setSignedOut} isOutlined isSmall>Sign out</Button>
                </main>
            )}
        </>
    );
}

Dashboard.displayName = "Dashboard";

export default Dashboard;
