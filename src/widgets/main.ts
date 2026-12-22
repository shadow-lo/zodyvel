import { mount } from 'svelte';
import '../styles/base.css';
import './widgets.css';
import Widgets from './Widgets.svelte';

mount(Widgets, { target: document.getElementById('app')! });
